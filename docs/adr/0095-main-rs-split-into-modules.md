# 0095. The command line code is split into modules

Date: 2026-12-23
Status: Accepted, narrows ADR 0054

## Context
`crates/freemapper-print-cli/src/main.rs` had grown to 5000 lines: the clap definitions, every command, every message
and their tests. ADR 0054 moved the command logic to `ops` and left all output lines in `main.rs`.

## Decision
- `main.rs` keeps `main`, `owns_stdout` and the macro `args!`.
- `args.rs` holds the clap types and the localised help, `errors.rs` the errors in words, `notes.rs` the notes in words
  with `Notice::describe`, `words.rs` numbers, names and lists, `tests.rs` the tests that were in `main.rs`.
- `commands/` has one file per group: `init`, `descriptions` (with `numbers accept`), `masks` and `sheets` (`render`,
  `frames`, `check`, `export`).
- The MCP server and the editor import the functions they share with the command line from these modules.

## Consequences
The program behaves as before: the functions moved without a change to their bodies. Older ADRs that name `main.rs` for
a message or a document function mean these modules.
