# ADR-0167: base utility expansion

- Status: Implemented
- Date: 2026-12-31
- Related: ADR-0131, ADR-0153, ADR-0156

## Context

The multicall utility lacked common Unix options and commands: `wc` always
printed all three counts, there was no `sort`, `mkdir`/`rm` had no recursive/
parent behavior in the utility, and there was no `uname`. The shell also has a
builtin `mkdir` that shadowed the utility.

## Decision

- `wc`: parse `-l`, `-w`, `-c` (and combined flags); no options keeps the
  historical three-field output. Only one input file/stdin; no filename column.
- `sort`: read stdin or one file into a growable buffer, split lines, insertion
  sort with `strcmp`; `-r` reverses. No numeric/key options.
- `mkdir -p`: create each path component, tolerating existing directories; the
  shell builtin implements the same `-p` path so it does not shadow the utility.
- `rm -r`: recursive removal; each directory is opened to fetch one name, then
  closed before recursing (the libc DIR table has only two slots). Regular
  files use `unlink`, directories `rmdir`.
- `uname`: fixed Capax identity (`Capax`, node `capax`, release `0.1`, version
  `1`, machine `arm64`) with no args, `-s/-n/-r/-v/-m`, and `-a`.
- Shell help lists sort/uname; shell smoke updated with:

  - `wc -l/-w/-c` on `one two` -> `1`, `2`, `8`;
  - unsorted `c/a/b` -> `head`/`tail` checks, reverse sort, `wc` = `3 3 6`;
  - `mkdir -p /tree/a/b`, test, `rm -r /tree`, test absence;
  - `uname` -> `Capax`, `uname -m` -> `arm64`.
- Shell smoke timeout raised to 300 seconds (standalone run about 73 s).

## Evidence

The shell smoke and full CI pass with the utility cases and all previous tests.

## Limits

- `sort` is O(n²), bytewise, no numeric/field/reverse-key options, no multiple
  inputs, no stability guarantee beyond insertion order.
- `wc` prints no filename and supports one input.
- `mkdir -p` handles one path; no mode; no multiple operands.
- `rm -r` handles one path, no `-f`, no symlinks (filesystem symlinks are not
  implemented), and reopens directories per entry (O(n²) syscalls for large
  directories).
- `uname` is hardcoded; there is no kernel/version query or hostname syscall.
