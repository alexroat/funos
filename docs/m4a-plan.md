# M4a plan - user-space visual stack

Status: **complete and accepted** (2026-12-18, ADR-0057). M4a.1 through M4a.7
are complete: arm64 QEMU virt with real device-tree discovery, the full visual
stack, and the x86_64 virtio-pci port. The reference target is arm64 QEMU virt
(ADR-0014). The acceptance in ADR-0008 is met on arm64 and the visual stack is
boot-validated on x86_64. M4a is accepted. Post-acceptance remediation is also
complete: x86_64 PCI INTx/PIC completion, a separate device-manager service,
terminal scrollback and QMP Shift, and x86_64 native exec/exec-smoke
(ADR-0058..0061). M4b.2 now provides virtio-blk sector I/O, a separate
persistent CAPAXFS filesystem service and graphical-shell file commands on QEMU
arm64 virt (ADR-0064..0066), M4c.1 adds a virtio-net ARP/ICMP service
(ADR-0067), M4d.1 adds virtio-snd playback (ADR-0068) and M4e.1 adds the QEMU
desktop shell (ADR-0069); the current board target is Orange Pi Zero 3 / H618
64-bit with QEMU arm64 virt as the pre-hardware path (ADR-0063). The H618
early-boot kernel/DTB/U-Boot-script scaffold is build-checked (ADR-0070) and
mainline U-Boot/SPL/ATF are built by an optional script (ADR-0071), a 64 MiB SD
image is assembled/mount-checked (ADR-0072), and a serial-initrd variant is
build-checked (ADR-0073); nothing has been flashed or booted physically yet.

## Fixed constraints

- No kernel framebuffer/video/keyboard driver. The kernel provides device
  resources, MMIO/IRQ/DMA mechanisms, and IPC; display, input, terminal, and
  device-manager policy live in user-space services (ADR-0006, ADR-0008).
- The display service is the only process that programs the GPU scanout. The
  terminal service draws into a surface capability; applications receive only
  surfaces or terminal sessions. The shell receives terminal handles, never the
  GPU device or raw keyboard device.
- Software bitmap glyphs only (8x16 cell, ASCII first); one full-screen surface;
  keyboard only. No compositor, window manager, mouse, FreeType, GPU
  acceleration, audio, storage, network, or POSIX.
- Large buffers cross service boundaries as capabilities/shared memory, not by
  copying through control messages.
- CI is headless. The visual stack is verified with QMP `screendump` and key
  injection plus a deterministic text transcript where practical. A visible
  QEMU window is for humans, not the CI source of truth.
- `make ci` keeps all four targets building and booting; M4a feature parity on
  x86_64 follows the arm64 slice.

## Increments

### M4a.1 - boot resource foundation (complete 2026-12-18)

- Real QEMU DTB retained for arm64; initrd is loaded explicitly and passed as
  `capax.initrd=<start>,<size>` via `/chosen/bootargs`. The standard DT initrd
  properties remain supported.
- `BootInfo` records up to 32 discovered root-level `virtio,mmio` transports:
  MMIO base/length and resolved GICv2 INTID. arm32/arm64 boot summaries and
  smoke assertions require 32 transports and the first descriptor.
- Evidence: `make ci` exit 0 in 133 s, 0 warnings, 100 host tests; init, shell,
  exec, SMP-exec, and AP-init arm64 tests pass on the real DTB.
- See ADR-0047.

### M4a.2 - endpoint capability transport (complete 2026-12-18)

- Endpoints carry one capability per message. `SYSCALL_ENDPOINT_SEND_CAP`
  (`0x1b`) moves the capability from the sender into the queue;
  `SYSCALL_ENDPOINT_RECV_CAP` (`0x1c`) installs a new handle in the receiver
  and returns the sender badge. Normal `SYSCALL_ENDPOINT_RECV` refuses a
  capability-bearing message and leaves it queued.
- A transfer requires `TRANSFER`; the sender duplicates first to keep a handle.
  Endpoint, notification, and shared-memory capabilities are transferable;
  process/thread/address-space capabilities are not; the sending endpoint
  cannot transfer its own object. Endpoint teardown releases queued references.
- No pre-baked surface/device handles are needed; `spawn` keeps its two-cap
  bootstrap path for compatibility. See ADR-0048.
- Host tests (103 total), kernel self-test, and user init self-test pass. The
  x86_64 32 KiB boot-stack overflow found here is fixed by 128 KiB stacks on all
  four targets (ADR-0049).
- Evidence: `make ci` exit 0 in 143 s, 0 warnings, 103 host tests; init, shell,
  exec, and AP-init smokes require the capability-transfer markers.

### M4a.3a - device directory, device capabilities and MMIO (complete 2026-12-18)

- The boot device table is copied into the object state; the arm64 init
  process receives a DeviceDirectory capability in bootstrap slot 1. New
  DeviceDirectory/Device object kinds are transferable; Device claims are
  exclusive and cleared when the Device object's final reference is released.
- New syscalls count/claim/map (`0x1d`/`0x1e`/`0x1f`). The arm64 map places the
  device page in a fixed 32-page device window at 768 MiB with Device-nGnRnE
  attributes. Normal user mappings, syscall copy validation, and address-space
  teardown treat the device window specially; MMIO cannot be used as an
  ordinary user buffer.
- The init device manager enumerates all 32 transports, claims/maps each, reads
  the VirtIO DeviceID at offset `0x008`, finds GPU (16) and input (18), keeps
  those Device capabilities, and releases the rest. `tools/qemu.py --visual`
  attaches the GPU/keyboard; `make m4a-probe-smoke` verifies the findings.
- Kernel and user init self-tests cover directory/claim lifecycle, MMIO
  rejection as a syscall buffer, and the no-device path. See ADR-0050.
- Evidence: `make ci` exit 0 in 149 s, 0 warnings, 104 host tests; all four
  target matrices and `m4a-probe-smoke` pass.

### M4a.3b1 - DMA and surface buffers (complete 2026-12-18)

- Added physically contiguous `DmaBuffer` objects with create/map/phys
  syscalls. Non-surface buffers are limited to 64 pages; surface buffers to 512
  pages (2 MiB). Physical addresses require `MANAGE`.
- Fixed user windows: DMA at 128 MiB (64 pages), surface at 256 MiB (512 pages),
  one mapping per window per process. Mappings are normal user memory, skipped
  by teardown and rejected by normal mappings; release defers frame freeing
  until mappings detach.
- Init creates/maps a one-page DMA buffer and a 300-page surface, reads the
  physical bases, and writes/reads the first and last pages. Kernel/user
  self-tests verify frame and mapping lifecycles. See ADR-0051.
- Evidence: `make ci` exit 0 in 58 s (incremental), 0 warnings, 105 host tests.

### M4a.3b2 - per-device IRQ delivery (complete 2026-12-18)

- Device claim reserves the device's GIC SPI in a dedicated `DEVICE_IRQS` route
  table; final Device release disables and clears it. Device `WAIT` gates
  `SYS_DEVICE_IRQ_WAIT`/`SYS_DEVICE_IRQ_ACK` (0x26/0x27).
- Blocking wait registers the waiter, targets the waiting CPU, enables the SPI,
  and sleeps; the GIC handler masks only that SPI, records pending, and wakes
  the waiter without taking process/capability/object locks. The driver clears
  the device and calls ACK; the kernel never acknowledges the device.
- GICv2 SPI enable/disable/clear-pending, Group 0, priority 0x80, and target
  programming. QEMU's uniprocessor `ITARGETSR` is RAZ/WI; the SMP task self-test
  verifies the target mask. The self-test initializes the GIC early, exercises
  the real handler pending path, and reads back enable/target; `sched::start`
  reinitializes the GIC before threads run.
- The init device manager verifies the user non-blocking wait/ack path. Live
  device-generated IRQ delivery and blocking wake were validated by M4a.4's
  first VirtIO control request. Evidence: `make ci` exit 0 in 149 s, 0 warnings,
  105 host tests. See ADR-0052.

### M4a.4 - VirtIO MMIO transport and display service (complete 2026-12-18)

- Added a no_std user-space modern virtio-mmio transport with magic/version/
  DeviceID checks, VERSION_1 negotiation, split queue setup (descriptor,
  available and used rings), one-in-flight chain submission, queue notify,
  interrupt status/ack, and config accessors.
- Added `capax-display-service`. Init hands it the GPU Device capability and
  revokes its own GPU capability. Display creates a 4-page DMA queue and a
  640x480 B8G8R8A8 surface, uses the real Device IRQ path for every control
  command, and issues GET_DISPLAY_INFO, RESOURCE_CREATE_2D, ATTACH_BACKING,
  SET_SCANOUT, TRANSFER_TO_HOST_2D, and RESOURCE_FLUSH. It renders a
  deterministic four-quadrant test pattern and stays alive holding the GPU and
  surface.
- QEMU `virt` defaults virtio-mmio to legacy version 1; the runner forces modern
  transport with `-global virtio-mmio.force-legacy=false` and configures the GPU
  at 640x480.
- Runner QMP support: screendump to PPM, expected screen size, repeatable pixel
  checks, and a built-in PPM parser. No host image library or OCR.
- `m4a-display-smoke` verifies the init/display markers, 640x480 screenshot, and
  four quadrant pixels. This is the first live device-generated GIC SPI and
  blocking-wake validation. Evidence: `make ci` exit 0 in 31 s (incremental),
  0 warnings, 105 host tests, 125 smoke OK results. See ADR-0053.
- QMP send-key and input service completed in M4a.5. Terminal-facing surface
  capability/damage protocol, terminal service, font and visual shell completed
  in M4a.6 (ADR-0055). x86_64 virtio-pci (M4a.7) and device recovery beyond
  reset remain.

### M4a.5 - virtio-input and input service (complete 2026-12-18)

- Added a no_std `capax-input-service`. Init creates an input event endpoint,
  gives the service the keyboard Device capability (cap0) and endpoint (cap1),
  and revokes its own keyboard Device capability. The shell/console never
  receive either.
- Added `MultiQueue` to `capax-virtio` because QEMU virtio-input consumes one
  descriptor per EV_KEY/EV_SYN event. The service pre-posts 8 event buffers,
  consumes used entries, and re-posts each descriptor.
- The service waits on the real keyboard GIC SPI through Device IRQ wait/ack,
  prints raw `capax-input: key type=1 code=30 value=1/0` transcript markers,
  and forwards `MSG_INPUT_EVENT` messages (type/code/value) on the endpoint.
  Key-to-text mapping is deferred to the terminal service.
- QMP runner `--script` supports raw `qmp` actions. `tools/input-smoke.json`
  waits for `capax-input: ready` and sends QMP `send-key` qcode `a`;
  `m4a-input-smoke` verifies the input IRQ and key code 30 down/up.
- Evidence: `make ci` exit 0 in 31 s (incremental), 0 warnings, 105 host tests,
  126 smoke OK results. See ADR-0054.
- Follow-up from M4a.6: the shell now receives a send-only terminal output
  capability (`SEND|DUPLICATE`) to the shared terminal output/event endpoint.
  It has no RECV right and never receives the keyboard Device or the raw
  keyboard-event receive side; the terminal is the only receiver.
- Accepted M4a limitation: QEMU virt places multiple virtio-mmio devices in one
  4 KiB page. MMIO grants are page-granular, so first-party display/input
  services may share that page; the shell never receives it. Revisit with an
  IOMMU later.

### M4a.6 - terminal service and visual shell (complete 2026-12-18)

- Display owns the surface. Init gives display a `display_control` endpoint;
  display duplicates the surface (`MAP|READ|WRITE|TRANSFER`) and creates a
  private damage endpoint (`SEND|TRANSFER`), sending both to the terminal over
  that one-way handoff. Damage returns on the private endpoint. The display
  remains the only GPU/scanout owner. Partial `TRANSFER_TO_HOST_2D` uses the
  rectangle's guest offset `(y*surface_width+x)*4`; zero was a real bug that
  duplicated the top-left strip and was fixed with the terminal screendump.
- Terminal service (`capax-terminal-service`) maps the 640x480 B8G8R8A8
  surface, renders an 80x30 grid with embedded ASCII 8x16 glyphs and a cursor
  bar, handles screen-height scrolling, maps Linux evdev key codes to text with
  shift state, and commits dirty rectangles. Multi-screen scrollback history
  with navigation is deferred; the acceptance uses the visible screen.
- Input service events and shell output share one terminal-read endpoint. The
  shell gets only a send-only terminal output capability (`SEND|DUPLICATE`) and
  its own shell-input endpoint; it never gets GPU, keyboard, surface, display,
  or raw-event receive capabilities. The terminal is the only receiver.
- Bitmap font: ASCII 0x20..=0x7e derived from public-domain `font8x8` by Daniel
  Hepper, based on public-domain IBM VGA fonts by Marcel Sondaar; 8x8 rows
  doubled to 8x16; attribution/license recorded in provenance.
- Init enters visual mode only when both GPU and keyboard are present and
  starts display, input, and terminal; the terminal spawns the native shell.
  GPU-only display smoke keeps the serial path and the static test pattern via
  `--gpu-only`.
- QMP runner `keys` actions type strings as sequential `send-key` commands.
  `tools/terminal-smoke.json` types `help`, then `echo hi`;
  `m4a-terminal-smoke` verifies the terminal/shell transcript and a 640x480
  QMP screendump with two pixel checks.
- Evidence: `make ci` exit 0 in 33 s (incremental), 0 warnings, 105 host tests,
  127 smoke OK results. See ADR-0055.
- M4a arm64 acceptance is met: the full-screen terminal shows a prompt, typed
  input reaches the shell, commands run, and CI verifies it headlessly without
  the shell receiving raw framebuffer or keyboard access. The x86_64 port and
  acceptance followed in M4a.7 (ADR-0056, ADR-0057).

### M4a.7 - x86_64 port and M4a review (complete 2026-12-18)

- Added `targets/x86_64-user-capax.json` and `targets/x86_64-user.ld`, x86_64
  builds of init/child/console/shell/shared/notifier/display/input/terminal,
  an x86_64 initrd, the `int 0x80` runtime ABI, the ELF loader/init-smoke path,
  shared/DMA mapping, and an initrd `init` process. Init, console, shell, probe,
  display, input, and terminal boot under QEMU `pc`.
- Extended DeviceInfo with VirtioPci/PCI metadata and added the
  `SYSCALL_DEVICE_INFO` DeviceDescription. The kernel scans QEMU/SeaBIOS-assigned
  virtio-gpu-pci (1af4:1050) and virtio-keyboard-pci (1af4:1052) modern BAR4
  capabilities, exposes common/ISR/device/notify offsets and the notify
  multiplier, and maps the 16 KiB BAR with an 8-page device-window stride.
  Device pages use PCD|PWT and are rejected as ordinary syscall buffers.
- Added `capax_virtio::Pci` and a transport enum; display/input services choose
  Mmio/Pci from DeviceDescription and keep the surface, damage, terminal, shell,
  and input-event contracts. x86_64 completion is polled (no PCI/MSI/IOAPIC
  route yet); the device IRQ syscall is a WouldBlock/NotSupported stub and ack
  validates the Device capability.
- QEMU x86_64 visual mode uses virtio-gpu-pci/virtio-keyboard-pci and
  `-vga none` so QMP screendump captures the 640x480 virtio-gpu scanout.
- Added x86_64 init-smoke, shell-smoke, and M4a probe/display/input/terminal
  smokes to CI. The terminal QMP test types `help` and `echo hi` and verifies
  transcript, three prompt markers, and a 640x480 screendump; the display test
  verifies four quadrant pixels.
- Evidence: `make ci` exit 0 in 56 s (incremental final run), 0 warnings, 105
  host tests, all four kernel builds, 133 smoke OK results. See ADR-0056 and
  ADR-0057.
- Limits: x86_64 polling; no general PCI/MSI/IOAPIC framework, hotplug, IOMMU,
  legacy I/O BAR, MSI-X, or kernel BAR assignment; one 640x480 surface/terminal;
  ASCII glyphs; no mouse/resize/compositor; no multi-screen scrollback history;
  init is the device manager; x86_64 has no exec-smoke and some SMP/AP smokes
  remain arm64-only.

### M4a post-acceptance remediation (complete 2026-12-18)

- **x86_64 interrupts:** PCI scan clears Interrupt Disable; legacy PIC vectors
  0x28..0x2f and PIC EOI are wired into the device-IRQ state. The qemu GPU/input
  line is shared, so drivers tolerate spurious wakes; ack leaves the line
  enabled for the other waiter. No MSI-X/IOAPIC yet (ADR-0058).
- **Separate manager:** the `device-manager` service receives the DeviceDirectory
  over a request endpoint, claims every device, sends a count and Device caps on
  a reply endpoint, and exits. Init retains probing/mapping/IRQ tests and class
  policy. One-shot, not restartable (ADR-0059).
- **Terminal UI:** eight-screen scrollback ring in BSS, PageUp/PageDown with
  markers, live snap on output/typing; QMP Shift chords and shifted terminal
  mapping; Shifted terminal-smoke command and dedicated scrollback smoke on both
  architectures (ADR-0060).
- **x86_64 exec:** native `SYSCALL_EXEC` image replacement, x86_64 execstress
  image/initrd, and exec-smoke coverage (ADR-0061).
- **Evidence:** `make ci` exit 0 in 178 s (full rebuild), 0 warnings, 105 host
  tests, four kernel builds, 136 smoke OK results. M4a remains accepted; the
  remediation addresses the main accepted limitations while mouse, compositor,
  Unicode, multi-terminal, a restartable manager, and MSI/IOAPIC stay out of
  scope.

### M4a acceptance review (complete 2026-12-18)

- ADR-0057 accepts M4a after checking the ADR-0008 visual-stack requirements,
  the arm64 reference-target evidence, the x86_64 port, all-four-target CI,
  QMP screendump/key-injection transcripts on both architectures, and the
  documented limitations. M4b storage work may start; it was not started in
  this round.

## Open points resolved before the relevant increment

- Exact capability-transfer wire ABI and error semantics: resolved by ADR-0048
  (M4a.2).
- Device capability rights resolved by ADR-0050 (M4a.3a); DMA/surface mapping
  resolved by ADR-0051 (M4a.3b1); per-device IRQ delivery resolved by ADR-0052
  (M4a.3b2); modern VirtIO transport, B8G8R8A8 scanout and QMP screendump
  resolved by ADR-0053 (M4a.4).
- Display/terminal surface capability sharing, private damage endpoint, and
  the one-way control handoff resolved by ADR-0055 (M4a.6).
- Input service and QMP send-key resolved by ADR-0054 (M4a.5); keyboard-to-text
  mapping and terminal IPC resolved by ADR-0055 (M4a.6).
- Font license/provenance resolved in M4a.6: public-domain `font8x8` by Daniel
  Hepper, based on public-domain IBM VGA fonts by Marcel Sondaar, 8x8 rows
  doubled to 8x16; ASCII 0x20..=0x7e. See `docs/provenance.md`.
- QMP screendump strategy resolved in M4a.4: built-in PPM pixel checks, no OCR,
  no host image library. The deterministic terminal transcript is resolved in
  M4a.6 via `capax-terminal: out` and `capax-terminal: prompt` markers.
- x86_64 user boot, PCI discovery, DeviceDescription, virtio-pci transport,
  polling completion, and the x86_64 visual stack resolved by ADR-0056 (M4a.7).
- M4a acceptance review resolved by ADR-0057; M4a is accepted and M4b storage
  is not started.
- Post-acceptance remediation resolved by ADR-0058 (x86_64 PCI INTx/PIC),
  ADR-0059 (separate one-shot device manager), ADR-0060 (terminal scrollback
  and QMP Shift), and ADR-0061 (x86_64 exec/exec-smoke).
