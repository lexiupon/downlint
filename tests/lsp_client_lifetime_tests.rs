//! Keep initialization blocked deterministically, without an enormous vault
//! or timing assumptions about how quickly the resolver indexes a machine.
#![cfg(unix)]

mod common;

use serde_json::json;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

struct Reap(Child);

impl Drop for Reap {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn exits_when_client_dies_during_initialize() {
    let vault = common::write_vault(&[("index.md", "# Index\n")]);
    let fifo = vault.path().join(".downlint.toml");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    // The advertised client need not be the direct parent of the server.
    let mut client = Reap(Command::new("sleep").arg("60").spawn().unwrap());
    let mut server = Reap(
        Command::new(env!("CARGO_BIN_EXE_downlint"))
            .arg("server")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"processId": client.0.id(), "rootUri": common::file_uri(vault.path())}})
    .to_string();
    write!(
        server.0.stdin.as_mut().unwrap(),
        "Content-Length: {}\r\n\r\n{}",
        body.len(),
        body
    )
    .unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        // open returns exactly when initialize opens the FIFO for reading.
        let _ = tx.send(std::fs::OpenOptions::new().write(true).open(fifo));
    });
    let _hold_initialize = rx.recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
    assert!(server.0.try_wait().unwrap().is_none());
    client.0.kill().unwrap();
    client.0.wait().unwrap();

    // Keep stdin open: it is the client death, not a read-loop EOF, that
    // must stop this process while its main thread is still in initialize.
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(status) = server.0.try_wait().unwrap() {
            assert_eq!(status.code(), Some(1));
            break;
        }
        assert!(Instant::now() < deadline, "server outlived its client");
        std::thread::sleep(Duration::from_millis(20));
    }
}
