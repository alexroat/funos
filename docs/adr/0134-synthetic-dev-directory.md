# ADR-0134: synthetic `/dev` directory and stat

- Status: Implemented
- Date: 2026-12-30
- Related: ADR-0113, ADR-0132

## Context

`/dev/null`, `/dev/zero` and `/dev/console` were openable by exact name, but
`/dev` was not a directory: `ls /dev` failed and path `stat` for device nodes
did not report char devices.

## Decision

- POSIX service:
  - `handle_list` recognizes `/dev` (and `/dev/`) and returns the names
    `null`, `zero`, `console` followed by completion;
  - `handle_stat` recognizes `/dev` as a directory and the three device names
    as char devices;
  - no change to the FS service or on-disk filesystems.
- `devtest` now checks `stat("/dev")` mode directory and `stat("/dev/console")`
  mode character device in addition to the existing `/dev/null`/`/dev/zero`
  and file tests.
- `posix-shell-smoke` runs `ls /dev` and sees `null`, `zero`, `console`.
- `/dev` is deliberately a small virtual namespace over the special-fd switch,
  not a device-manager-backed filesystem.

## Current limits

- Only these three names; no `random`, `full`, tty devices, symlinks, device
  numbers or permissions.
- The synthetic listing uses the existing POSIX opendir/readdir protocol; it
  is not a general mounted filesystem.
- `stat` for `/dev` works by exact path; `chdir("/dev")`/relative paths and
  `open("/dev")` are not supported as directory operations.
- No readdir d_type detail (C returns DT_UNKNOWN), no inode/device numbers.
- No `/dev` entries from the device manager; no hotplug or permissions.
- Only `/dev` is synthetic; `/dev/` trailing slash is accepted by listing but
  not normalized for all operations.

## Verification

- `ls /dev` prints `null`, `zero`, `console`; `devtest` verifies dir/char modes.
- Existing `/dev/null`/`/dev/zero`/`/dev/console` open/read/write tests, file
  and socket tests remain green.

## Evidence

- `ls /dev` prints null, zero, console; `devtest` verifies `/dev` directory and
  `/dev/console` char modes.
- CI: 242.72 s, 159 smoke OK, 0 warnings, 105 host tests; full initrd 535,136
  bytes; H618 base 436,728 bytes; native image 304,568 bytes.
