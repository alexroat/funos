# ADR-0074: M4e.2 desktop pointer, clickable launchers and window hide/show

- Status: Accepted milestone (2026-12-18)
- Date: 2026-12-18
- Scope: QEMU arm64 desktop usability
- Related: ADR-0069

## Context

M4e.1 delivered a keyboard-only desktop with decorative launcher icons. The
user asked for something good enough on QEMU before testing H618. A mouse made
the desktop materially more usable without changing the native microkernel
model.

## Decision

1. Add `--mouse` to the QEMU runner; only opt-in visual runs (interactive
   desktop and its smoke) attach `virtio-mouse-device`/`virtio-mouse-pci`.
   Existing M4a input/terminal tests keep one keyboard.
2. Init accepts an optional second input device. The generic input service is
   instantiated twice (keyboard and pointer) and both forward EV_KEY, EV_REL
   and EV_ABS through the shared input endpoint; the mouse button codes are
   EV_KEY 0x110+.
3. The desktop terminal draws a 16x16 save-under pointer, handles relative
   pointer motion, and adds click actions:
   - launcher **Terminal** shows/focuses the terminal window (if hidden);
   - launcher **Files** shows the window and sends `ls` to the shell;
   - launcher **System** shows the window and sends `help`;
   - red/yellow title buttons hide the window.
   Shell output updates the grid even while the window is hidden; a later
   `render_screen` repaints the current grid. The normal 80x30 terminal path is
   unchanged.
4. Add `desktop-mouse-smoke`: QMP input-send-event moves the pointer from
   (400,300) to the Files icon, clicks it and verifies the shell output
   (`capax-terminal: out mouse`), with the 640x480 screenshot and four pixel
   checks. `make desktop-demo` now enables the mouse.

## Evidence

- `desktop-smoke` still passes (4 pixel checks and filesystem commands).
- `desktop-mouse-smoke` passes: Files icon click produces `capax> ls` and
  `mouse`; two `capax-input: ready` lines and
  `capax-init: pointer input started` are present.
- Full `make ci`: exit 0 in 54.1 s incremental, 0 warnings, 105 host tests,
  144 smoke OK results including desktop mouse.

## Limits and next

- Single window; no drag, maximize, multi-window compositor, focus policy or
  task switcher. The Files/System icons launch shell commands, not standalone
  applications.
- Pointer works with QEMU's relative mouse; no absolute tablet support.
- No mouse on H618 yet (no H618 display/input drivers).
- POSIX/libc/C toolchain remain the next user-requested objective (ADR-0075).
