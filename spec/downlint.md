# Downlint — Product Behavior

**Status**: Living document. Higher level than `spec/linting.md`; where the two ever differ
on behavior, `spec/linting.md` wins. This document describes the **product surface** — what
a user sees and can do. It deliberately omits implementation detail: the code is the source
of truth for *how*.

---

## 1. What downlint is

Downlint is a markdown **linter and language server** for knowledge bases. Its reason to
exist is to keep links valid as a knowledge base evolves: it detects broken and ambiguous
links, completes link targets, and rewrites every reference when a file, attachment, or
heading is renamed.

It has two surfaces that share one resolution engine and one rename engine:

- a **CLI checker** — for CI, scripts, and one-off checks
- an **LSP server** — for editors

## 2. What it checks

Link validity across wiki links, markdown links, images, embeds, heading anchors, explicit
file-like attachments, and mapped external URIs. Diagnostics are namespaced semantic slugs
(`link/*`, `heading/*`, `uri/*`); the full table is in `spec/linting.md` §4.

**The normative rule conditions — what must hold — are in `spec/linting.md`.** This
document does not restate them.

## 3. Interfaces

### 3.1 CLI

Six top-level commands. `downlint` with no subcommand runs the check.
(RFC 0018: the former `rename-file` / `rename-link` / `resolve` / `graph`
subcommands were consolidated under the `file` and `link` command groups.)

| Command | Purpose |
|---|---|
| `downlint [PATH]` (alias `check`) | Check a file or directory; print diagnostics; exit by severity. |
| `downlint init` | Scaffold a `.downlint.toml` in the workspace root (refuses to overwrite without `--force`). |
| `downlint server` | Run the LSP server over stdio. |
| `downlint file rename` | Move a markdown file or attachment on disk and rewrite every link pointing at it. |
| `downlint link rename` | Rewrite a logical link-target identifier workspace-wide (no disk move). |
| `downlint link resolve <TARGET>` | Show what a link target resolves to: documents, attachments, folders, URI mappings. |
| `downlint link graph <FILE>` | The link graph around a note: incoming (backlinks) and outgoing links. |
| `downlint link coverage` | Notes with no incoming links (orphans) and no outgoing links (deadends). |
| `downlint link unresolved` | Every broken link, as `source:line:col  target`. |
| `downlint info` | Show what downlint sees: the resolved workspace (mounts, schemas, documents, conflicts). |

**`check`** — key flags (defaults in parentheses):

| Flag | Default | Effect |
|---|---|---|
| `--root <DIR>` | inferred | Override workspace root. |
| `--format <text\|json>` | `text` | Output format. |
| `--min-severity <info\|warning\|error>` | `warning` | Filter output; exit code reflects the filtered set. |
| `--color <auto\|always\|never>` | `auto` | ANSI coloring. |
| `-v / --verbose <N>` | `2` | Logging to stderr (independent of `--min-severity`). |
| `--fix` | off | Apply safe fixes in place (v1: `heading/nbsp` NBSP→space), then re-run. |
| `-w / --watch` | off | Re-run after debounced file changes. |
| `--stdin` (or `-`) | off | Check one document from stdin, resolved against the current workspace. The document is linted as `<stdin>.md` at the workspace root (relative links resolve against the root); workspace documents are indexed as targets only, so only the piped document is diagnosed. |
| `--allow-uri-sync` | off | Permit a `[[schemas]]` `verify_cmd` subprocess execution (safety gate). |
| `--no-uri-hints` | off | Suppress `uri/no-mapping`. |

- **Exit codes**: `0` clean at the chosen severity · `1` issues found · `2` error
  (bad path, config parse failure, failed `--fix` write).
- **Text output**: `{rel_path}:{line}:{col}: {severity}: {message} [{CODE}]`.
- **JSON output**: array of `{path, range, severity, code, message, related}`.
- **No-config / no-files hints**: a directory-based `check` (not `--stdin`, not a single
  explicit file) prints an informational stderr hint when no `.downlint.toml` is found —
  suggesting `downlint init` — and/or when the workspace contains no markdown. Suppressed
  by `--quiet`. These never affect the exit code.

**`resolve`** — target resolution query (RFC 0012). Given a link target, list
**every** destination it resolves to, with the reason each matched. It uses the
existing matching rules exactly (RES-03/04/05/06/07, including the RFC 0013
Obsidian-compatible path interpretation) — it predicts wiki-link `check`
behavior and introduces no new diagnostics. It is not a Markdown-link mode:
bare extensionless inline attachments can resolve in `check` without resolving as
bare wiki-style query targets. Eligible directory paths without trailing `/` are
`broken`, with trailing-slash guidance in text output and optional `directory_hint`
in JSON (RFC 0024).

| Flag | Default | Effect |
|---|---|---|
| `<TARGET>` | *(required)* | The link target (wiki-link target grammar: title/stem, explicit path, folder target, optional `#anchor`, or `scheme://…`). An empty target, or a target consisting only of `#anchor`, is a bad argument. |
| `--root <DIR>` | inferred | Override workspace root. |
| `--from <DOC>` | workspace root | Resolve **source-relative** targets (`./…`/`../…`) as if the link were in this document (must name a document in the index — primary or mounted — else exit 2). Bare wiki `path/file` and `/…` targets are root-relative and ignore `--from` (RFC 0013). |
| `--format <text\|json>` | `text` | Output format. |
| `--include-prefix` | off | Also list prefix candidates when `wiki.obsidian_prefix` is off (advisory: never affects status or exit code). |
| `--allow-uri-sync` | off | Permit `verify_cmd` subprocess execution for URI targets (safety gate). |

- **Statuses and exit codes**: `0` = `resolved` (exactly one destination),
  `external` (web scheme, LNK-03), or `mapped-present`; `1` = `broken` (no
  destination), `ambiguous` (more than one), `unmapped`, `mapped-missing`, or
  `mapped-placeholder`; `2` = bad arguments / config error. The scriptable
  contract: exit 0 iff the target is safe to use as a link as-is.
- **Destinations** report: namespace path, H1 title, match kinds (`path`,
  `stem`, `title`, `prefix` in canonical order; `attachment` and `directory` are
  single), mount attribution, and per-destination anchor existence (advisory —
  it does not change status or exit code).
- **URI targets** (RES-07): the mapping status is reported — `mapped-present`,
  `mapped-missing`, `mapped-placeholder` (rewrite + stat + verify), `unmapped`,
  or `external`. Anchors on URI targets are not supported (reported as a note;
  `check` emits `link/broken-anchor` for such links).
- **Text output**: `{status} — {n} destination(s):` followed by one line per
  destination. **JSON output**: a single object with `target`, `anchor`,
  `status`, `destinations[]`, `prefix_candidates[]`, and `scheme`.

**`link graph` / `link coverage` / `link unresolved`** — read-only link
queries (RFC 0015; consolidated under `link` by RFC 0018). Project the
existing resolution graph into navigation reports. They introduce no new
diagnostics and change no resolution semantics. The graph is built
**complete**: every document's links are resolved, not just the linted ones
— a mount with `lint = false` is targets-only for `check`, but its links
still appear here.

| Query | Lists |
|---|---|
| `link graph <FILE>` | **Incoming**: every reference in any note that resolves to `FILE` (one line per occurrence). **Outgoing**: all of `FILE`'s outgoing references, each with its resolution status. |
| `link coverage` | **Orphans**: notes with no incoming document link. **Deadends**: notes with no outgoing document link. |
| `link unresolved` | Every broken link, as `source:line:col  target`.

- **`<FILE>`** (`link graph`) names a document by workspace-relative path
  (primary) or namespace path (mounted; the `as` prefix with its leading `/`
  stripped), matched case-insensitive — the same rules as `link resolve
  --from`. A `<FILE>` not in the index is an error (exit 1). The path shown
  in the incoming section is exactly what you pass back in.
- **Document link**: a reference counts as a link to a note when its
  destination is an indexed document, reached directly or via a heading
  (`[[Note#H]]`). Attachments, folders, tags, and link definitions are not note
  links. Ambiguous references are not confirmed links to any note (they
  contribute to no query; `check` reports them as `link/ambiguous`).
- **Outgoing vs `deadends`**: the outgoing section of `link graph <A>` shows
  *all* outgoing references; the deadends section of `link coverage` counts
  *document links* only. A note whose only outgoing references are broken or
  non-document targets appears in both.
- **Self-links** count in both directions (a self-linking note is neither an
  orphan nor a deadend).
- **Flags**: `--root <DIR>` (override workspace root) and `--format
  <text|json>` (default `text`) follow each subcommand.
  No `--stdin` (queries need the full index) and no `--allow-uri-sync` (a
  read-only query never runs a schema's `verify_cmd`; URI targets are stat-only).
- **Exit codes**: `link graph` — `0` `<FILE>` in index (either or both
  sections may be empty) · `1` `<FILE>` not in index · `2` bad args / config
  error. `link coverage` — `0` both sections empty · `1` at least one section
  non-empty · `2` bad args / config error (so `downlint link coverage ||
  echo clean` gates CI). `link unresolved` — `0` none found · `1` found ·
  `2` bad args / config error. Exit codes are **independent of `--format`**.
- **Text output** (default): sectioned — a header with the row count, then
  one indented line per result (sorted, 1-based); an empty section renders
  its header with a count of `0` and no rows. `link graph`: `incoming (n)`
  rows are `{source}:{line}:{col}`; `outgoing (n)` rows are
  `{line}:{col}  {target}  →  {destination | <unresolved> | <ambiguous>}`.
  `link coverage`: `orphans (n)` / `deadends (n)` are one note path per line.
  `link unresolved` has no section header: one line per broken link,
  `{source}:{line}:{col}  {target}`.
- **JSON output** (`--format json`): a single pretty-printed envelope per
  query. `link graph`: `{"query": "graph", "file": <canonical namespace
  path>, "incoming": [...], "outgoing": [...]}` where `incoming[]` entries
  are `{"source", "line", "col"}` and `outgoing[]` entries are `{"line",
  "col", "target", "status", "destination"}` with `status` =
  `"resolved" | "unresolved" | "ambiguous"` and `destination` the path(s) or
  `null`. `link coverage`: `{"query": "coverage", "orphans": [{"path"}],
  "deadends": [{"path"}]}`. `link unresolved`: `{"query": "unresolved",
  "results": [{"source", "line", "col", "target"}]}`. Empty sections are `[]`.

**`info`** — the resolved-workspace report (RFC 0016). A read-only, *descriptive*
view of what downlint sees: it projects the **resolved** workspace (not the config
file) into a report. It builds the index and resolved mounts but never resolves
links, so it introduces no diagnostics and changes no resolution semantics. It
always operates on the full workspace (like `link`), never a single file.

| Flag | Default | Effect |
|---|---|---|
| `--root <DIR>` | inferred | Override workspace root. |
| `--format <text\|json>` | `text` | Output format. |

- **Report sections** (top to bottom): header (version, workspace root, config
  file or `(defaults)`, file extensions); **mounts** (one line each: the `as`
  prefix or `(none)`, the resolved absolute `path`, `lint`, the document count,
  a presence marker); **schemas** (one line each: the `uri` prefix, the expanded
  absolute `to`, `auto_verify`, whether a `verify_cmd` is set, a presence
  marker); **documents** (total / primary / mounted); **conflicts** (one line per
  namespace collision, or `none`).
- **Presence marker**: `✓` when the folder exists on disk, `✗ missing` when it
  does not. For a mount this is the resolved `path`; for a schema the expanded
  `to`. These markers are **informational** — they never affect the exit code.
- **Document counts**: a document is *mounted* when it was loaded from a mount
  (attributed to that mount's `as`, or `path` when there is no `as`); otherwise
  *primary*. `total = primary + mounted`. A `lint = false` mount's documents are
  still counted (they are indexed, just not linted).
- **Exit codes**: `0` workspace loaded and report printed — **even if** some
  mounts/schemas point at missing folders (shown as `✗ missing`) · `2` bad args /
  config error (no workspace found, config parse/validation failure, or a schema
  `to` that cannot be expanded because an environment variable is unset). There is
  **no exit `1`**: `info` never "finds" a problem the way `check`/`link` do.
  (A validating `doctor` command — exit 1 on problems — is a possible follow-up.)
- **Security**: `info` never calls the link resolver, so a schema's `verify_cmd`
  is never executed and no URI reference is resolved. There is no
  `--allow-uri-sync` flag.
- **Text output** (default):
  ```
  downlint 0.11.0
  workspace   /Users/jiacao/notes
  config      /Users/jiacao/notes/.downlint.toml
  extensions  md, markdown

  mounts (2)
    /kb       /Users/jiacao/kb       lint=yes   42 docs  ✓
    (none)    /Users/jiacao/archive  lint=no     7 docs  ✓

  schemas (1)
    icloud://assets/  →  /Users/jiacao/Library/…/assets  auto_verify=yes  verify_cmd=no  ✓

  documents  56 total  (47 primary · 9 mounted)
  conflicts  none
  ```
  An empty section renders its header with a count of `0` and no rows.
- **JSON output** (`--format json`): a single pretty-printed object
  `{version, workspace, config, file_extensions, mounts[], schemas[], documents,
  conflicts[]}`. `config` is `null` when no `.downlint.toml` was found;
  `mounts[].as` is `null` when the mount has no `as`. `mounts[]` entries are
  `{as, path, lint, docs, exists}`; `schemas[]` entries are `{uri, to, expanded,
  auto_verify, verify_cmd, exists}`; `documents` is `{total, primary, mounted}`;
  `conflicts[]` entries are `{mount, detail}`. Empty sections are `[]`.

**`init`** — scaffold a `.downlint.toml` in the workspace root (cwd, or `--root <DIR>`).
Common options are written active (at their defaults) so the file doubles as a reference;
advanced options are commented out for opt-in. Refuses to overwrite an existing
`.downlint.toml` unless `--force`. Exit `0` created · `2` already exists (no `--force`) or
not a directory.

**`file rename` / `link rename`** — required `--from` / `--to`; `--dry-run` prints the plan
without applying; `--root` as above.

- **Exit codes**: `0` success (or no-op) · `1` blocked by a pre-existing Warning/Error
  diagnostic · `2` conflict (path/prefix collision, extension-class mismatch) · `3` bad
  arguments / config error / source not found.
- `file rename` infers markdown-vs-attachment from the source extension — the user never
  picks. `link rename` rewrites a bare identifier and moves nothing.

### 3.2 LSP

LSP over stdio (JSON-RPC 2.0, `Content-Length` framing, UTF-16 positions). The **shipped**
surface:

- **Lifecycle**: `initialize`, `initialized`, `shutdown`, `exit`. When the client
  supplies a positive `initialize.processId`, the stdio server monitors that
  process independently of indexing and exits if the client dies, even during
  initialization. With a null or omitted PID, normal stdio lifecycle applies.
- **Text sync**: `didOpen`, `didChange`, `didClose` (full-text semantics). Opened or
  edited documents are **upserted** into the index — a file that did not exist at
  `initialize` (even an unsaved buffer) becomes a resolvable link target without a
  restart (RFC 0022). Closing a buffer that was never saved removes it from the index
  again (no ghost documents). Only paths with configured `core.file_extensions`
  enter the document index, regardless of editor language ID (RFC 0024). Opening,
  changing, or closing a plain attachment never promotes it into a parsed Markdown
  document or supplies note/heading matches. Unsaved non-document buffers do not
  satisfy filesystem attachment existence checks.
- **Diagnostics**: pushed via `publishDiagnostics` after a **debounced background
  re-index** (~300 ms after the last edit, capped at 2 s under a continuous stream of
  changes — the re-index runs off the request loop so typing and completion stay
  responsive on large workspaces) and after
  `didRenameFiles`; the initial index at `initialize` is synchronous. Each diagnostic
  carries `source: "downlint"` so editors can attribute it alongside other servers
  (e.g. Marksman). Diagnostics are published *differentially*: a document whose
  diagnostics change — including when they are **cleared** (e.g. a link that was broken
  while typing and is resolved once a completion is accepted) — gets a fresh
  `publishDiagnostics`, with an empty list clearing the editor's stale markers. On the
  initial publish only documents that *have* diagnostics are sent, so a large workspace
  does not emit one empty notification per clean document at startup.
- **Completion**: wiki document (`[[foo`), wiki heading (`[[#`), and tag (`#`) prompts;
  trigger characters `[`, `#`, `(`; case-insensitive subsequence matching.
- **Code intelligence**: `hover`, `definition`, `references`, `documentSymbol`.
- **Rename**: `prepareRename` + string-only `textDocument/rename` (replaces the link-target
  or heading text at the cursor; never moves files); `workspace/didRenameFiles` keeps the
  index consistent after an editor-driven disk rename.
- **File freshness** (RFC 0022): the index is no longer a static `initialize` snapshot.
  `workspace/didCreateFiles` / `didDeleteFiles` are recorded and reconciled against disk
  on the next re-index, and a **filesystem watcher** on the workspace root covers disk
  changes that produce no editor notification at all (e.g. Neovim's built-in client sends
  no file-operation notifications): a created file becomes a resolvable target, and a
  deleted file re-raises `link/broken` for links that resolved to it. Reconciliation never
  overwrites or removes an open editor buffer — the editor's text is authoritative while a
  document is open.
- **Code actions**: rename actions are offered — `refactor.rename.link-target` and
  `refactor.rename.heading` (and `refactor.rename.file` is advertised).

*(Non-normative status note: the rename code actions are offered but their end-to-end edit
path is still landing — the **CLI is the working rename surface today**. Not yet shipped:
code lenses, semantic tokens, pull diagnostics, TOC / create-missing-file code actions,
`documentHighlight`, `completionItem/resolve`, and the `workspace/didChangeConfiguration`
handler. See `spec/linting.md` §6.3 and the code.)*

### 3.3 Configuration

`.downlint.toml` in the project, plus a user-level config; precedence **project > user >
defaults**; unknown keys are a hard parse error (fail-fast, exit 2).

**Normative semantics of every key: `spec/linting.md` §5.**

## 4. Rename (product behavior)

Downlint's core differentiator: rename something, and every reference is rewritten.

**Four rename kinds** (two CLI subcommands; the CLI collapses file/attachment into
`file rename`):

| Kind | Element | Trigger |
|---|---|---|
| File | a markdown document | `file rename` / `refactor.rename.file` |
| Attachment | a non-markdown asset (image, PDF, XLSX…) | `file rename` / `refactor.rename.file` |
| Heading | H1–H6 heading text | `refactor.rename.heading` (LSP only — no CLI) |
| Link target | a bare identifier, no disk move | `link rename` / `refactor.rename.link-target` / F2 |

**What gets rewritten** (file/attachment rename): the path portion of wiki links, markdown
links, and reference definitions — preserving `|alias`, `#heading`, and URL fragments.
New paths are computed relative to each referencing document (cross-subtree moves yield
`../`). References from mounts are included.

For attachment moves (RFC 0024), only occurrences resolving to the moved attachment
are rewritten: unrelated same-name, unresolved, ambiguous, or other-document links
in the same source are left alone. Replacements must still resolve to the moved file;
`[[./report]]` becomes an explicit attachment path such as `[[./topic]]`, never a bare
note identifier `[[topic]]`. If existing wiki document matching would intercept the
replacement (for example `topic.md`), refuse the unsafe attachment rename as a conflict
instead of redirecting the link. Reference-definition URLs are checked independently in
source documents, including definition-only documents; labels and usages stay unchanged.

**Heading rename** rewrites only the `#section` portion of every referencing link.

**Safety rules the user must know:**

- **Conflicts** (exit 2 / refused): the new path already exists as a different file; a
  prefix collision when `wiki.obsidian_prefix` is on; or an extension-class change
  (`.md`→`.pdf` is rejected).
- **Blocking rule** (exit 1 / refused): a rename is refused if any document that would be
  rewritten contains a Warning or Error diagnostic *other than on the very occurrence being
  rewritten*. Info never blocks. Fix the diagnostic, then re-run.
- **No force/override** in v1.
- `--dry-run` previews the full plan; application is text-first-then-disk.

## 5. Workflows

- **Local links** (RFC 0024): inline Markdown names the exact file path, including
  extensionless `LICENSE`; `.md` is not inferred. Bare wiki targets retain note matching.
  Directory links require trailing `/`: `(report)` and `(./report)` are both broken
  if the path is a directory, with guidance to use `(report/)` or `(./report/)`.

- **CI**: `downlint` as a gate; `--format json` for machines; `--min-severity error` to
  gate on errors only; `--color never` for logs.
- **Editor**: `downlint server` over stdio — push diagnostics, completion, hover/definition/
  references, string-only F2 rename; `didRenameFiles` keeps indexes consistent.
- **KB maintenance**: `file rename` / `link rename` to evolve the base; `--dry-run` to
  preview; the blocking rule forces cleanup of pre-existing diagnostics first.
- **Link navigation**: `link graph` for per-note link panels (incoming + outgoing);
  `link coverage` / `link unresolved` for KB audits and CI gates.
- **Workspace introspection**: `info` to see what downlint sees — resolved mounts
  (paths, `as` prefixes, doc counts), schemas (expanded `to`, presence), and namespace
  conflicts. The first thing to run when debugging mount/schema configuration.
- **Cloud assets**: declare `[[schemas]]` to map a URI to a local folder;
  `check` stats the resolved path and (per `auto_verify`) flags evicted placeholders.
- **Quick single-doc check**: `echo '# Title' | downlint -`.

## 6. What downlint is not

- **Not a formatter or general style linter** — checks are link-centric (plus `heading/nbsp`).
  `textDocument/formatting` is never implemented (markdown is whitespace-sensitive).
- **Not a sync tool** — downlint only *validates* external assets (stat + verify); it never
  downloads or hydrates them. A missing or evicted cloud file is reported as `link/broken`.
- **Rename non-goals**: no `willRenameFiles`; no reference-label rename; no
  extension-class-changing renames; no frontmatter path references; no CLI heading-rename
  subcommand (LSP-only by decision); no combined heading+document rename.
- **v1 LSP exclusions**: folding ranges, `workspace/symbol`, and the `will*` file-operation
  methods are deferred (see `spec/linting.md` §6.3).

## 7. Pointers

| Question | Where |
|---|---|
| What must hold (normative behavior) | `spec/linting.md` |
| What is open / not yet shipped | `TODO.md` |
| Why a decision was made | `spec/linting.md` §8 (amendment history) |
| How it is built | `src/` |
| History | `CHANGELOG.md` |
