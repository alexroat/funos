# ADR-0089: per-client POSIX reply endpoints with capability-transfer registration

- Status: Implemented (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0080, ADR-0086, ADR-0088

## Context

ADR-0088 gave each PID its own fd/cwd state, but all C clients still received
replies on the shell's original POSIX reply endpoint. Two clients with
outstanding requests could take each other's replies (for example parent and
fork child both using POSIX). A real multi-client user-space service needs
per-client reply capabilities while keeping the request endpoint shared.

## Decision

- On the first POSIX operation in a C process, libc creates a private reply
  endpoint. `endpoint_send_cap` **moves** a capability out of the sender, so
  libc first duplicates the endpoint with
  `RIGHTS_SEND|RIGHTS_RECV|RIGHTS_DUPLICATE|RIGHTS_TRANSFER`, sends the
  duplicate to the POSIX service in a `MSG_POSIX_REGISTER` message, and keeps
  the original capability to receive the acknowledgement and future replies.
- The POSIX service now receives every client message with
  `endpoint_recv_cap_blocking`. A registration message carries the new reply
  endpoint capability; the service stores it in the client PID record, sends
  the registration DONE on it and uses it for all later replies for that PID.
  Normal requests carry no cap and use the stored reply capability.
- Re-registration (same PID after exec) replaces and revokes the old service
  reply capability. `MSG_POSIX_EXIT` closes the client's fds and revokes its
  reply capability. Clients that never register retain the original bootstrap
  reply capability as a legacy fallback.
- C `fork()` resets the child's libc registration flag so the child registers a
  new endpoint on its first POSIX call; the parent keeps its own endpoint.
  Exec starts a fresh C runtime, which registers again for the same PID.
- The request endpoint remains shared. The service is still one process and
  handles requests sequentially, but each client has an independent reply
  inbox.

## Evidence

- `forktest` now runs 64 POSIX `chdir`/`getcwd` iterations in the child while
  the parent runs 64 `getcwd` iterations before waiting; both retain their
  isolated cwd and the shell continues (`funos-fork: cwd-ok`).
- All POSIX file/dir/stdin/hello/shell smokes pass with per-client registration.
- Full rebuild CI after the kernel/reply changes: 113.34 s, 149 smoke, 0 warnings,
  105 host tests; incremental follow-up: 107.33 s.

## Limits

- This is still a single POSIX VFS service, not an authoritative process server
  owning PID namespaces, fork/wait authority, process groups or signals.
- Registration is lazy at first POSIX use; a non-POSIX C program never
  registers. The 64-iteration stress is a useful regression test but not a
  formal concurrency proof.
- Exec leaves the old client-side reply endpoint capability in the process cap
  table until exit (the service revokes its own reference on re-registration);
  cap slots are finite. No per-client request endpoints; all clients share one
  request queue.
- 16 clients, 16 fds, stdio 0..2 console caps; no signals/process groups,
  arm64-only full-copy fork, no CoW/shared mapping, initrd-only exec.
