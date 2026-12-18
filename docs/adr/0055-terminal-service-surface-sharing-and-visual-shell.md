# ADR-0055: M4a.6 terminal service, surface sharing and visual shell

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: arm64 user-space surface/damage handoff, terminal service, bitmap
  font, and the native visual shell
- Related: ADR-0008 (visual stack), ADR-0050 (device capabilities),
  ADR-0053 (virtio-gpu/display), ADR-0054 (virtio-input/input service)

## Context

M4a.4 made the display service the only GPU/scanout owner and rendered a static
test pattern. M4a.5 made a separate input service emit raw `MSG_INPUT_EVENT`
messages. M4a.6 must let a terminal draw into the same surface without giving
the shell the GPU device, the raw keyboard device, or the raw input-event
endpoint's receive side, and must produce a visual shell verified headlessly.

The display service creates the surface; the terminal must receive a surface
capability and tell the display which rectangles changed. The shell needs to
read typed text and write output, but must not be able to enumerate raw keys or
program the scanout. Init remains the device manager; the terminal is a user
service, not a kernel driver.

## Decision

### Surface and damage handoff

1. Init creates a `display_control` endpoint and passes it to the display
   service as bootstrap cap 1. The display keeps the GPU Device capability as
   cap 0 and remains the only process that programs the GPU.
2. After the test pattern and initial flush, the display creates a private
   `damage` endpoint. It duplicates the surface with
   `MAP|READ|WRITE|TRANSFER` and duplicates the damage endpoint with
   `SEND|TRANSFER`, then sends both as capability messages on
   `display_control`: first `MSG_DISPLAY_SURFACE` with width/height, then
   `MSG_DISPLAY_DAMAGE_ENDPOINT`.
3. `display_control` is a one-way handoff channel: display only sends the two
   capability messages; terminal only receives them. Damage returns on the
   private endpoint. The terminal sends `MSG_DISPLAY_DAMAGE` rectangles through
   that endpoint; the display receives and commits each rectangle with
   `TRANSFER_TO_HOST_2D` followed by `RESOURCE_FLUSH`.
4. The display service's partial transfer offset is
   `(y * surface_width + x) * 4`, not zero. QEMU's virtio-gpu implementation
   reads a rectangle from the guest backing at the given offset with the
   resource stride; using zero for a partial damage rectangle duplicates the
   top-left surface strip into the target rectangle. This was found and fixed
   with the terminal screendump.
5. The terminal maps the surface capability at its surface window and never
   maps the GPU Device or the display's control endpoint after receiving the
   two capabilities. The display remains the only scanout owner.

### Terminal service and shell boundary

6. Init enters visual mode when both a GPU and a keyboard are discovered. It
   starts display, input, and terminal; the terminal spawns the native shell.
   The shell receives no GPU Device, no keyboard Device, no surface capability,
   and no display capability. With only a GPU (the M4a.4 display test) init
   stays on the serial console/shell path, and the runner uses `--gpu-only` so
   the static test pattern remains observable.
7. The terminal reads raw input events and shell output from one endpoint and
   multiplexes by message tag. The shell gets a **send-only** output capability
   (`SEND|DUPLICATE`) for that endpoint and a separate shell-input endpoint for
   typed text. The shell cannot receive the raw key-event stream; the terminal
   is the only receiver on the shared output/event endpoint. Init and the input
   service retain their endpoint capabilities.
8. The terminal maps Linux evdev codes to ASCII (letters with shift state,
   digits, space, Enter, Backspace, and common punctuation), forwards bytes to
   the shell input endpoint, and renders shell output in an 80x30 grid on the
   640x480 B8G8R8A8 surface. It draws glyphs, a cursor bar, screen scrolling,
   and sends dirty-rectangle damage after output updates.
9. The bitmap font is ASCII 0x20..=0x7e, 8x16 cells (8x8 rows doubled). It is
   derived from `font8x8` by Daniel Hepper (public domain, based on
   public-domain IBM VGA fonts by Marcel Sondaar); the attribution remains in
   the source and provenance. No external image asset is used.
10. The terminal prints a deterministic line transcript to serial:
    complete shell output lines as `funos-terminal: out <line>`, plus
    `funos-terminal: prompt` whenever a fresh `funos> ` prompt appears. The
    prompt and command/output lines also appear on the framebuffer.

### QMP test path

11. The QMP runner's script actions accept `keys`: a string converted to a
    sequence of QMP `send-key` commands (letters/digits, space, Enter,
    Backspace and common punctuation; uppercase/shift injection is not part of
    the test action). A QMP socket is created for `keys` actions in addition to
    raw `qmp` and screendump actions.
12. `tools/terminal-smoke.json` waits for `funos-terminal: ready`, types
    `help`, waits for the help output transcript, then types `echo hi`.
    `m4a-terminal-smoke` requires the init/display/input/terminal markers, the
    terminal surface marker, the shell-ready line, the echoed commands, the
    help and echo output lines, three prompt markers, and a QMP screendump with
    640x480 plus two pixel checks (a known `f` glyph pixel and a black
    background pixel).

## Verification

- `make ci`: exit 0 in 33 s (incremental final run), 0 warnings, 105 host
  tests (26 ABI + 79 kernel-core), all four kernel builds, 127
  `funos-smoke: OK` results.
- `m4a-terminal-smoke`: 13 QMP `send-key` events for `help` and `echo hi`;
  transcript lines `funos-terminal: out funos-shell: ready`,
  `funos-terminal: out funos> help`,
  `funos-terminal: out commands: help, echo <text>, run <image>, exec <image>, exit`,
  `funos-terminal: out funos> echo hi`, `funos-terminal: out hi`, and three
  `funos-terminal: prompt` markers; QMP screendump 640x480 with two pixel
  checks.
- The resulting framebuffer shows the prompt, help output, echoed `echo hi`,
  `hi`, and the final prompt with cursor. The earlier zero-offset partial
  transfer bug produced duplicated top rows and was fixed before acceptance.
- Init/shell/exec/AP-init, `m4a-probe-smoke`, `m4a-display-smoke` (GPU-only,
  static test pattern), and `m4a-input-smoke` remain green. The serial shell
  path and visual shell path are both verified.

## Limits

- arm64 modern virtio-mmio first; x86_64 virtio-pci remains M4a.7 at the time
  of this ADR. Follow-up: M4a.7 ported this same terminal/visual stack to
  x86_64 with a polling virtio-pci transport (ADR-0056) and M4a was accepted
  (ADR-0057). Post-acceptance, ADR-0060 added an eight-screen terminal
  scrollback and QMP Shift input; mouse, compositor, Unicode, and
  multi-terminal scope remain future work.
- One full-screen 640x480 surface and one terminal; one keyboard/seat; EV_KEY
  only. No mouse, resize, multiprocess terminal sessions, or compositor.
- The terminal renders ASCII glyphs with a cursor and screen-height scrolling.
  A multi-screen scrollback history with navigation is not implemented yet;
  this is a follow-up on the terminal UI, not part of the M4a.6 acceptance.
- The shell's shared output endpoint is the same object as the input-event
  endpoint, but the shell's capability is send-only. The terminal is the only
  receiver; a future shell refactor should split these into separate endpoints
  when a second output consumer is needed.
- QMP `keys` does not synthesize Shift/uppercase; the terminal's key map can
  handle Shift events, but the runner's test action only emits unshifted keys.
- No font antialiasing, Unicode, text selection, or scrollback navigation.
