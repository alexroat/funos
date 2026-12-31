# ADR-0142: POSIX shell as the arm64 terminal default

- Status: Implemented (arm64 terminal/desktop default; x86_64 remains native)
- Date: 2026-12-31
- Related: ADR-0107, ADR-0108, ADR-0137

## Context

The graphical terminal started the native Rust shell by default. The C POSIX
shell was reachable through the `posix` command, but the user-facing shell was
still the native one. The target is userland above POSIX while window/terminal
services remain native for now.

## Decision

- Add a small native launcher image `poshell` (shell built with feature
  `auto-posix`): it starts the POSIX service and, when POSIX setup succeeds,
  spawns the C `sh` image with the POSIX endpoints and exits.
- If POSIX setup fails (for example no filesystem shared page), `poshell` runs
  the native shell loop instead, so the terminal remains usable.
- Terminal/desktop gain feature `posix-shell`: arm64 terminal and desktop spawn
  `poshell`; x86_64 terminal remains on the native `shell`.
- If `poshell` is missing, the terminal falls back to spawning native `shell`
  (native-only/H618 images without the launcher remain usable).
- C shell compatibility additions for terminal use:
  - `save <path> <text>` writes text plus newline and prints `saved`;
  - `mkdir <path>` prints `mkdir ok`;
  - `cd <path>` prints `cd ok` (matching the native terminal shell);
  - help string lists save/mkdir.
- Tests updated to the C shell prompt `capax-sh> ` and `capax-sh builtins:`;
  desktop-smoke/mouse/posix, fs-terminal (FAT32 + ext4/reboot), arm64
  terminal/scrollback use POSIX shell. x86_64 terminal tests keep the native
  shell.
- arm64 terminal/scrollback smoke targets now attach a FAT32 image because the
  POSIX service needs the filesystem shared page; this is the normal desktop
  configuration.

## Current limits

- Display/input/window/terminal services are still native; only the shell and
  POSIX program environment moved above POSIX. Full UI-over-POSIX is future.
- Native image/H618 terminal still uses the native shell fallback (no poshell
  image in those initrds).
- POSIX shell requires a mounted filesystem for POSIX service startup; without
  it the native fallback is used.
- C `save` is a shell convenience, not a POSIX utility; C shell `mkdir`/`cd`
  output is intentionally compatible with native terminal tests/UX.
- x86_64 terminal remains native (POSIX/C toolchain is arm64 reference).
- Native shell remains available via `run sh`/`posix` icon and on serial.

## Verification

- `desktop-smoke`, `desktop-mouse-smoke`, `desktop-posix-smoke`: C shell prompt
  and commands after the POSIX switch.
- `m4b-fs-smoke` / `m4b-fs-ext4-smoke`: save/cat/ls/mkdir/cd/long-name paths
  through the C shell and persistence/reboot.
- `m4a-terminal-smoke-arm64` and scrollback: C shell help/echo and scrolling.
- x86_64 terminal targets continue using the native shell script.

## Evidence

- CI: 235.08 s, 159 smoke OK, 0 warnings, 107 host tests; desktop, fs-terminal,
  arm64 terminal and scrollback targets pass with C shell; x86_64 targets pass
  with the native shell.
- Manual fallback checks: full initrd without disk and native image without
  poshell both start native shell in the terminal.
