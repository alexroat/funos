# ADR-0092: making the POSIX shell accessible in the graphical terminal

- Status: Implemented UX/access layer (2026-12-18)
- Date: 2026-12-18
- Related: ADR-0069, ADR-0074, ADR-0082, ADR-0091

## Context

The graphical desktop terminal still hosts the **native shell**; all POSIX work
was reachable only by typing `run sh`. The user testing the graphical shell
therefore saw no visible change from the POSIX rounds. This was an access and
discoverability problem, not a kernel/POSIX mechanism gap.

## Decision

- Add a `posix` command to the native shell. It runs the C POSIX shell on the
  already-created POSIX service endpoints (equivalent to `run sh`).
- Add a visible **POSIX** desktop launcher (below System) that focuses the
  terminal window and sends `run sh` to the terminal's native shell. The icon
  uses the same click-region model as the existing Terminal/Files/System
  launchers.
- Advertise `posix` in the native shell help and update all help expectations.
- Add `desktop-posix-smoke`: a graphical-terminal QMP smoke that types `posix`,
  verifies `funos-sh: ready`, runs `pwd` (`/`) and `echoargs one two`
  (`funos-args: 3 echoargs one two`).
- Extend the existing mouse smoke to click the POSIX icon after the Files click
  and verify `funos-sh: ready`, covering the launcher's mouse path.

The native shell remains the terminal's default host; the POSIX shell is one
click/command away. This preserves the native shell's filesystem commands and
the existing desktop tests while making the POSIX layer visible.

## Evidence

- `desktop-posix-smoke`: `posix` → `funos-sh: ready` → `pwd` → `/` →
  `echoargs one two` → `funos-args: 3 echoargs one two`.
- `desktop-mouse-smoke`: Files click → `ls` output `mouse` → POSIX icon click →
  `funos-sh: ready`; 640x480 mouse/pixel checks remain green.
- Existing `desktop-smoke`, `terminal-smoke`, Linux/other-target terminal smokes
  retain their native-shell expectations with the updated help line.
- Full rebuild CI: 113.43 s, 150 smoke, 0 warnings, 105 host tests; incremental
  follow-up: 112.52 s, 150 smoke.

## Limits

- The graphical desktop is still one window with the native shell as default;
  no POSIX shell window manager, no tabbed native/POSIX shells, and the title
  remains the native terminal title. Switching back from POSIX requires `exit`.
- This does not resolve the remaining POSIX gaps: authoritative process server,
  signals/process groups, per-process stdio/credentials, sockets/threads/
  timers, POSIX `/dev`, full libc, and arm64-only fork/CoW/exec. Those require
  separate kernel/user-space work, not UI access.
