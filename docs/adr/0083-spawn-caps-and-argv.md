# ADR-0083: `spawn_caps`, fifth bootstrap capability and C argv

- Status: Implemented process-startup milestone (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0075, ADR-0080, ADR-0082

## Context

The minimal C shell could only launch images by name; its utilities were shell
builtins. External programs need arguments. The existing four-capability
`spawn` ABI already uses all four slots for output, input and POSIX
request/reply, so an argv channel has nowhere to live. Passing arguments
through console input would mix them with stdin and break native images.

## Decision

Add a generic process-startup mechanism, not POSIX policy:

- `SYSCALL_SPAWN_CAPS` (native ABI `0x29`) takes a name and a user array of up to
  eight capability handles, copies the array, and creates the child with those
  capabilities installed in order. The existing four-capability `spawn` is
  unchanged.
- Bootstrap handles `0x8001..0x8008` are defined (`BOOTSTRAP_CAP0..7`); the
  initial-capability installer now handles up to eight slots and
  `reset_bootstrap_slots` clears all reserved slots. There is no kernel
  knowledge of argv, files, PIDs or POSIX.
- A C child gets a fifth capability (`cap4`, `0x8005`) for an argv channel.
  The C shell creates an endpoint, sends NUL-separated argument bytes as
  `MSG_ARGV_CHUNK` messages plus `MSG_ARGV_END` **before** spawning, and passes
  the endpoint as the fifth capability. Queue capacity limits the stream to
  seven chunks plus end; the shell line limit keeps typical commands well
  inside that.
- The C runtime checks `cap4` non-blockingly; if an argv stream is present it
  reads the chunks, splits them into NUL-terminated strings and calls
  `main(argc, argv)`. Existing `main(void)` programs remain ABI-compatible.
  Without `cap4` (native-shell `run`), argc is zero and argv is null.
- The C shell's `run <image> [args...]` now tokenizes arguments (whitespace,
  no quoting yet), creates the argv endpoint, uses `capax_spawn_caps` and
  releases both the process and argv handles after wait.
- `user/posix/examples/echoargs.c` demonstrates `main(argc, argv)` and is
  included in the initrds. To fit the H618 256 KiB initrd, C images now use
  `targets/arm64-user-c.ld` (RX text+rodata, RW data/bss without unnecessary
  padding) and `capax-cc` links with `--strip-all`; each C ELF is about 12.6 KB.
  The full initrd is 248,520 bytes.

## Evidence

- C shell smoke: `run sh`, builtins, `run hello`, then
  `run echoargs one two` prints
  `capax-args: 3 echoargs one two` and exits 0; all existing C hello/cfile/
  stdin/dir, shell/desktop, FS and H618 checks remain green.
- Full rebuild CI after the kernel ABI change: exit 0 in 209.48 s, 0 warnings,
  105 host tests, 149 smoke OK. The follow-up incremental CI result is recorded
  in `docs/status.md` (72.92 s, 149 smoke, 0 warnings).
- `spawn` without a fifth cap still runs existing native/C images; the C
  runtime handles a missing argv channel.

## Limits and next

- No `fork`, `exec`, PIDs, waitpid, process groups or signals yet; the child
  still shares the active POSIX fd table/cwd rather than inheriting a forked
  copy. `argv` is only wired through the C shell; the native shell's `run`
  still has no arguments.
- No environment, quoting/escaping, pipes/redirection/scripts/glob, or
  standalone utilities beyond the `echoargs` demonstration; shell builtins
  remain the base utilities.
- Argv data is limited by the small endpoint queue and message payload; C
  images are static and arm64-only. The H618 initrd is close to its 256 KiB
  limit; future C images need ELF trimming, a minimal H618 initrd or fewer
  demo images.
- Next: per-process POSIX state/process server, fork/exec and signals; C
  `stat/fstat` and stdio; more real utilities with argv.

## Later change

ADR-0147 extends the startup stream with an environment section while keeping the
same 8-message startup queue bound. See `docs/adr/0147-environment-and-startup-stream.md`.
