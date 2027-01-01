# ADR-0180: native terminal local input echo

- Status: Implemented
- Date: 2027-01-01
- Related: ADR-0057, ADR-0060, ADR-0069

## Context

The native terminal service rendered shell output and accepted evdev keyboard
input, but did not render typed input in its 64x20/80x30 grid. Interactive users
and QMP screenshots therefore saw prompts and outputs but not the commands that
produced them, unlike a conventional Unix terminal.

## Decision

- Add a local echo path in the terminal service for printable bytes, newline,
  CR and backspace. It draws into the terminal grid and advances the cursor, but
  does not append to the shell-output line buffer or the serial
  `capax-terminal: out` log.
- The shell still receives the original input bytes exactly as before; serial
  smoke expectations and shell behavior are unchanged.
- Pointer-launcher commands are unchanged.
- Validate with the desktop/QMP pixel smokes and the `m4a` terminal
  scrollback/QMP tests in addition to the new visual Unix demo.

## Evidence

`make unix-demo` produces a readable terminal screenshot with commands and
outputs; desktop, desktop-posix, desktop-mouse and arm64 m4a-terminal smoke
tests pass. CI passed with **328.70 s, 159 smoke OK, 0 warnings and 107 host
tests**; metrics are recorded in `docs/status.md`.

## Limits

- This is local display echo, not a full terminal line discipline: no cursor
  keys, history, password masking, canonical editing, signal generation or
  serial echo semantics.
- Terminal output logs (`capax-terminal: out`) remain shell-output-only, so the
  serial transcript does not contain typed commands.
- The terminal service is native user space (allowed by the scope); only the
  shell and userland utilities run above the POSIX service.
