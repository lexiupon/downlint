# RFC 0025 — Bound the stdio server lifetime to its LSP client

Status: Accepted (0.15.8)

## Problem

A Neovim session can exit before downlint responds to `initialize`. The initial
workspace index is synchronous: neither an exit notification nor EOF can be
observed by the request loop until indexing finishes. Repeated editor sessions
can therefore leave multiple servers indexing the same workspace after the
clients that requested the work have gone away.

## Decision

Monitor the positive process ID supplied in the LSP initialize request outside
the request loop. On Unix, probe existence without sending a signal; on Windows,
wait on a process handle. If the client is gone, terminate the dedicated stdio
server without waiting for indexing. Permission errors are not evidence of death.
Clients that do not supply a usable PID retain the existing stdio lifecycle.

Checking the advertised client, rather than assuming it is the direct parent,
also works with launcher wrappers. This does not change workspace selection or
make indexing faster while the editor is alive. A subprocess regression test
holds initialization open and checks that the server exits on client death.
