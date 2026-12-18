# ADR-0069: M4e.1 desktop shell on QEMU arm64 virt

- Status: Accepted milestone (2026-12-18)
- Date: 2026-12-18
- Scope: user-visible desktop shell over the existing terminal/display stack
- Related: ADR-0055, ADR-0057, ADR-0066, ADR-0068

## Context

The M4a visual shell was a full-screen 80x30 terminal. The user asked to see
funos run on QEMU with a desktop or a graphical framebuffer that feels usable,
not only a text console. The display/input/terminal services already provide a
640x480 B8G8R8A8 surface, virtio-keyboard input, damage commits, scrollback and
the shell filesystem channels. A full compositor/window manager and pointer
device are not implemented.

## Decision

1. Add a compile-time `desktop` feature to the existing terminal crate. It
   keeps the same shell, filesystem, key mapping, scrollback and display
   protocol, but renders a desktop:
   - 640x480 dark gradient wallpaper;
   - a 28-pixel top panel (`funos desktop`, `QEMU arm64`, `640x480`);
   - three decorative launcher icons on the left (Terminal, Files, System);
   - a framed `Terminal - funos shell` window with a 64x20 terminal grid at
     (96,60), title bar and three title buttons;
   - a bottom taskbar (`funos desktop`, `QEMU virt`).
   The terminal's origin, clear/damage rectangles, cursor and scrollback are
   parameterized so the same emulator code works in both layouts.
2. Add an init `desktop-ui` feature. It spawns the `desktop` image instead of
   `terminal` when both GPU and input are present. The normal init and terminal
   image remain the default for all existing tests.
3. Build a separate `desktop.elf`, `init-desktop.elf` and
   `initrd-desktop.img`; the desktop initrd contains the same service set plus
   the desktop image. No kernel change is required.
4. Add `make desktop-smoke` (QMP keys, 640x480 screendump and four pixel checks)
   and `make desktop-demo` (interactive QEMU window with a persistent demo
   disk). The QMP transcript types `help`, `save hello world`, `cat hello`,
   `ls` and checks the saved file, showing that the desktop window contains the
   real shell/filesystem, not a static mock.

## Evidence

- Screenshot: [docs/images/m4e-desktop-shell.png](../images/m4e-desktop-shell.png).
- `make desktop-smoke`: shell ready, `save`/`cat`/`ls`, 640x480 screendump with
  four pixel checks (top panel, title bar, terminal interior, bottom panel).
- Final `make ci`: exit 0 in 57.2 s (incremental), 0 warnings, 105 host tests,
  143 smoke OK results including the desktop smoke.
- The normal 80x30 terminal QMP tests, filesystem persistence, network, audio,
  H3 and all baseline targets remain green.

## Limits and next

- Keyboard-only: no pointer/mouse device, no clickable icons, no window
  manager, no compositor, no multiple windows. The Files/System icons are
  decorative.
- The desktop is the terminal service with a desktop front-end; it is not a
  general-purpose GUI toolkit.
- QEMU arm64 virt only; no H618 HDMI/display drivers yet.
- Next: pointer/mouse and window management UX, then resume the H618
  U-Boot/SPL/DTB and physical-board bring-up (the user paused that work to see
  the QEMU desktop).
