# ADR-0132: `/dev/console` through native console capabilities

- Status: Implemented (output and single-byte input verified)
- Date: 2026-12-30
- Related: ADR-0059, ADR-0085, ADR-0113, ADR-0126

## Context

The POSIX `/dev` front-end only exposed `/dev/null` and `/dev/zero`, backed by
internal special fds. `/dev/console` should exercise the native console service
instead of inventing another serial path in the POSIX service.

## Decision

- The native shell passes its console output/input endpoint capabilities to the
  POSIX service as **bootstrap cap6/cap7** via `spawn_caps` (8 cap slots).
  `install_initial_caps` strips TRANSFER/MANAGE from initial caps, so a later
  capability transfer from the shell cannot work; spawn-time caps preserve
  SEND/RECV/DUPLICATE and are the correct mechanism.
- Because absent network caps are zero and `spawn_caps` skips zero slots, the
  shell always fills all eight positions: when there is no network, it passes
  FS endpoint placeholders at cap4/cap5 and sets `MSG_POSIX_SETUP.words[0]` to
  1 only when real network caps were available. The POSIX service attaches the
  network only when this flag is set. This keeps cap6/cap7 stable.
- POSIX service:
  - `/dev/console` opens as special kind 3 (char device);
  - writes split into <=52-byte output messages sent to console cap6;
  - reads receive an input byte from console cap7 (blocking, one byte per
    `read`);
  - fstat reports char-device mode; poll reports ready; close releases the fd.
- No kernel mechanism or POSIX service capability policy change; the POSIX
  service is a trusted system service mediating the device caps.
- `consoletest` opens `/dev/console` O_WRONLY, writes `capax-console: ok\n` and
  closes; `consoleinputtest` opens O_RDONLY and reads one byte. The shell smoke
  sends `consoleinputtest\rQ`; the queued `Q` is consumed by the POSIX service,
  printed as `capax-console-input: Q`, and is not treated as a shell command.

## Current limits

- Input is single-byte per read and blocking; the input smoke test sends one queued byte after the command line.
- The POSIX service is single-threaded: blocking `/dev/console` read stalls
  other POSIX clients. A dedicated console-reader thread/queue is future work.
- Console input is shared/racy with the shell, C stdio and other readers on the
  same endpoint; `/dev/console` is not a separate tty, has no controlling
  terminal, termios, line discipline, job control or signals.
- No `/dev` directory listing or permissions; `/dev` is a small name switch.
- No bridge to the device manager; these pseudo devices and console are
  special-cased in the POSIX VFS, not device-manager handlers.
- `MSG_NOSIGNAL`/other console I/O errors are generic; no nonblocking console.
- The setup flag occupies `words[0]` of `MSG_POSIX_SETUP`; a future ABI version
  should formalize the setup payload.

## Verification

- `posix-shell-smoke`: `/dev/console` open/write prints `capax-console: ok`;
  `/dev/null`/`/dev/zero`, all file/thread/network tests and all-target CI
  remain green.

## Evidence

- `posix-shell-smoke` prints `capax-console: ok` from `/dev/console` and
  `capax-console-input: Q` from the device input path; all /dev/null,
  /dev/zero, socket and desktop-POSIX targets remain green.
- CI: 242.89 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  765,048 bytes; H618 base 494,216 bytes; native image 304,568 bytes.
