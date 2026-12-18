# ADR-0054: M4a.5 virtio-input keyboard service and QMP key injection

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: user-space virtio-input raw keyboard service and QMP send-key test path
- Related: ADR-0050 (device capabilities), ADR-0052 (per-device IRQ),
  ADR-0053 (virtio-mmio/display)

## Context

M4a.4 proved VirtIO/IRQ/DMA with the GPU. The keyboard is the second VirtIO
device and the future terminal's input source. The init device manager
currently owns only the GPU through the display service; the input Device
capability is retained by init. The shell and console services must never
receive the raw keyboard device. QMP key injection and a headless raw-event
transcript are needed before the terminal service can be built.

QEMU's virtio-input HID device consumes **one available descriptor per input
event** (an EV_KEY event and its EV_SYN report are separate descriptors). A
single-buffer event queue therefore reports `virtio_input_queue_full` and
never delivers an event. The input driver must pre-post multiple event buffers
and recycle each used descriptor.

## Decision

1. Add `funos-input-service`, a separate arm64 user image. Init creates an
   input event endpoint, passes the keyboard Device capability as bootstrap
   cap 0 and the endpoint as bootstrap cap 1, and revokes its own keyboard
   Device capability. Init keeps the endpoint for the future terminal service;
   the shell/console never receive the keyboard Device or the event endpoint.
2. Add a reusable `MultiQueue` to `funos-virtio` for devices that consume one
   single-descriptor buffer per report. The queue pre-posts individual buffers,
   exposes used entries `(descriptor, len)`, and allows the caller to re-post
   each descriptor after reading its event.
3. The input service:
   - maps the keyboard MMIO, negotiates the modern virtio-mmio transport with
     DeviceID 18, and configures event queue 0 with 8 descriptors and 8
     64-byte device-writable event buffers;
   - waits on the keyboard's real GIC SPI via Device IRQ wait/ack for each
     completion, acknowledges the device interrupt status, parses used buffers,
     and re-posts each used descriptor;
   - keeps raw events raw: for EV_KEY it prints
     `funos-input: key type=1 code=30 value=1` (raw type/code/value) and sends
     a `MSG_INPUT_EVENT` message containing `(type, code, value)` on the event
     endpoint;
   - ignores non-key events locally while recycling their descriptors. Key
     codes are Linux evdev codes from virtio-input; key-to-text mapping is the
     terminal service's responsibility.
4. Runtime adds `MSG_INPUT_EVENT` and `input_event_message`/`input_event`
   helpers. The endpoint is a capability; no shell access is involved.
5. QMP runner extensions:
   - `--script` actions now accept `{expect, send?, qmp?}`. `qmp` is a raw QMP
     command object; when the expected serial marker is seen, the runner opens
     the QMP socket, performs `qmp_capabilities`, sends the command, and closes
     the connection. The runner does not consider the test complete until all
     required markers and the whole script are complete.
   - A QMP socket is created when a screendump or any `qmp` script action is
     requested. The existing screendump path remains unchanged.
   - `tools/input-smoke.json` waits for `funos-input: ready` and sends QMP
     `send-key` with qcode `a`.
6. `m4a-input-smoke` requires the keyboard device/input-service markers,
   the live input IRQ, and both raw key events (down `value=1`, up `value=0`).

## Verification

- `make ci`: exit 0 in 31 s (incremental final run), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), all four kernel builds, 126 `funos-smoke: OK`
  results.
- `m4a-input-smoke` prints `funos-qmp: send-key`, `funos-input: irq ok`,
  `funos-input: key type=1 code=30 value=1`, and
  `funos-input: key type=1 code=30 value=0`. The QMP key code maps to KEY_A=30.
- Init/shell/exec/AP-init, `m4a-probe-smoke`, and `m4a-display-smoke` remain
  green; the display service and input service coexist, and the input Device
  capability is no longer held by init after handoff.

## Limits

- The input service currently emits raw events to the serial transcript and
  the event endpoint; the terminal service will consume the endpoint in M4a.6.
- No key-to-text mapping, terminal service, font, shell framebuffer, or
  deterministic terminal transcript yet.
- One keyboard/seat; EV_KEY only. Other input event types are ignored while
  their descriptors are recycled; QMP key injection is the only tested source.
- No status queue/LED handling, EV_REP negotiation, mouse/gamepad/touch, or
  device recovery beyond reset.
- The event endpoint queue holds up to 8 messages; with no consumer yet, the
  one-key smoke fits. The terminal service must drain it. 
- arm64 modern virtio-mmio only; x86_64 virtio-pci comes with M4a.7.
- The `--script` qmp action is raw; the terminal test will add key sequences and
  transcript expectations, but no OCR/image library is used.
- Follow-up (M4a.6, ADR-0055): the input event endpoint is consumed by the
  terminal service. The terminal's shell receives only a send-only terminal
  output handle (`SEND|DUPLICATE`) to the shared terminal output/event endpoint,
  with no RECV right; the shell never receives the keyboard Device or the raw
  event receive capability.
