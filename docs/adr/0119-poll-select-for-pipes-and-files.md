# ADR-0119: poll/select for pipes, regular files and pseudo devices

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0116, ADR-0117

## Context

ADR-0116/0117 limited readiness to socket fds; pipes and regular files
returned `POLLNVAL`. A Unix shell or service needs readiness on pipes (data or
EOF), regular file fds and pseudo devices.

## Decision

- POSIX service `MSG_POSIX_POLL` now classifies the app fd:
  - pipe read end: readable when buffered data exists or no writer remains;
  - pipe write end: writable when a reader remains and ring has space;
  - regular file fd: readable and writable (regular file semantics);
  - `/dev/null` and `/dev/zero`: readable and writable;
  - socket: existing net-service readiness path.
- C `poll`/`select` need no new API; they receive the readiness bits.
- `polltest` in the shell verifies:
  - empty pipe not readable, data makes it readable, EOF after writer close;
  - `select` on a pipe with timeout 0;
  - a newly created regular file is writable-ready;
  - `/dev/null` is readable and writable.
- No kernel mechanism or POSIX policy moved into the kernel.

## Current limits

- Console stdio fds (0/1/2) are not pollable yet; C stdio uses direct console
  mappings for some descriptors and those are not mapped to poll readiness.
- Pipe readiness uses the 512-byte ring and process-server pending state; there
  is no level/edge distinction or POLLPRI.
- Regular files always report ready, including at EOF, matching POSIX
  "regular files are always ready" expectations but without file-specific
  notifications.
- `select` remains socket/pipe/file only; no pselect/epoll.
- Polling is C-side retry with usleep for blocking interest; no futex/event
  queue.
- No SIGCHLD async, socket shutdown/options or peer credentials.

## Verification

- `polltest` passes in `posix-shell-smoke` for pipes, select, regular file and
  `/dev/null`.
- Existing socket poll/select, TCP server, UDP, signal, thread and all-target
  tests remain green.

## Evidence

- `polltest` in `posix-shell-smoke` passes pipe empty/data/EOF, select timeout 0,
  regular-file writability and /dev/null both directions.
- CI: 216.91 s, 159 smoke OK, 0 warnings, 105 host tests; full QEMU initrd
  623,784 bytes; H618 base 440,368 bytes; native image 300,472 bytes.
