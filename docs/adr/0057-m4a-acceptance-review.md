# ADR-0057: M4a visual-stack acceptance review

- Status: Accepted (2026-12-18); M4a complete
- Date: 2026-12-18
- Scope: M4a acceptance against ADR-0008 and the M4a plan
- Related: ADR-0008, ADR-0050, ADR-0053, ADR-0054, ADR-0055, ADR-0056

## Context

ADR-0008 defines the first visual stack: a single full-screen terminal with a
native shell, user-space display/input services, capability-based device
ownership, and a headless QMP evidence path. The M4a plan requires arm64 QEMU
virt validation with real device-tree discovery, then an x86_64 port, all four
targets building and booting, and docs/ADRs/metrics before M4b storage work
starts.

## Acceptance evidence

### Arm64 reference target

- **Real device tree discovery:** BootInfo parses the QEMU virt DTB and records
  the 32 virtio-mmio transports, GIC INTIDs, and the initrd handoff
  (M4a.1). The init device manager claims/maps the device directory entries and
  identifies GPU (16) and input (18) (M4a.3a).
- **Capability-based user device access:** DeviceDirectory and Device
  capabilities, per-device DMA/surface buffers, MMIO mapping, and the GIC SPI
  wait/ack path are kernel mechanisms. Display, input, terminal, and shell are
  user-space processes; no kernel video, keyboard, or framebuffer driver exists.
- **VirtIO MMIO transport and display:** `capax-virtio` modern virtio-mmio;
  `capax-display-service` owns the GPU, creates a 640x480 B8G8R8A8 resource,
  draws the deterministic test pattern, and is verified by QMP screendump
  (M4a.4, ADR-0053).
- **VirtIO input:** `capax-input-service` owns the keyboard, uses the 8-buffer
  `MultiQueue`, waits on the live GIC SPI, and emits raw EV_KEY events and
  `MSG_INPUT_EVENT`; QMP `send-key` is verified (M4a.5, ADR-0054).
- **Terminal and native shell:** The display shares a surface capability and a
  private damage endpoint with the terminal. The terminal maps the surface,
  renders an 80x30 grid with embedded 8x16 ASCII glyphs, a cursor, screen
  scrolling, and evdev-to-text mapping. It consumes input events and shell
  output, spawns the native shell, and commits damage rectangles. The shell
  receives only a SEND|DUPLICATE terminal output handle and its own input
  endpoint; it has no GPU, keyboard, surface, display, or raw-event receive
  capability (M4a.6, ADR-0055).
- **Headless verification:** QMP key sequences type `help`, then `echo hi`;
  deterministic transcript lines and three prompt markers are required; a
  640x480 QMP screendump verifies a known glyph pixel and a black background.
  The partial-transfer guest offset bug was found and fixed during this
  verification.

### x86_64 port

- **User boot path:** A dedicated x86_64 user target/linker, runtime `int 0x80`
  ABI, ELF loader/init-smoke path, x86_64 initrd, shared/DMA/device mapping,
  and init/console/shell/child/shared/notifier services boot under QEMU pc
  (ADR-0056).
- **PCI discovery and capabilities:** The kernel scans PCI, discovers QEMU
  virtio-gpu-pci (1af4:1050) and virtio-keyboard-pci (1af4:1052), parses modern
  BAR4 capabilities, and exposes Device capabilities plus `DeviceDescription`.
  Init remains the device manager and hands the Device caps to display/input;
  device pages are mapped uncached and rejected as ordinary syscall buffers.
- **VirtIO PCI transport and services:** The same display/input/terminal
  services use `Transport::Pci` and the same surface, damage, and terminal
  contracts. Completion uses the polling path; there is no PCI/MSI interrupt
  route in this M4a slice. The TCG boot is fully headless.
- **Visual acceptance:** x86_64 QMP keys, transcript, and 640x480 screendump
  produce the same terminal image and text as arm64. The display test pattern
  is verified with four quadrant pixels using `--gpu-only`. x86_64 init-smoke,
  shell-smoke, probe, input, and terminal smokes are in CI.
- **All four targets:** x86_32, x86_64, arm32, and arm64 kernel builds and
  base smokes remain green. x86_64 visual services are built for the port;
  x86_32/arm32 are not visual targets for M4a.

## Checklist and decision

| M4a requirement | Result |
| --- | --- |
| arm64 QEMU virt real DTB discovery | Met |
| capability-based user-space device access | Met (DeviceDirectory/Device, init manager) |
| user-space device manager | Met as the init service; standalone manager deferred (ADR-0050) |
| VirtIO MMIO transport | Met on arm64 |
| virtio-gpu 2D display service | Met on arm64 and x86_64 |
| virtio-input keyboard service | Met on arm64 and x86_64 |
| terminal with embedded bitmap glyphs | Met; ASCII 8x16, cursor, screen scroll; multi-screen scrollback navigation deferred |
| native shell in full-screen framebuffer terminal | Met; SEND-only shell output handle, no raw device/surface/event RECV |
| QMP screendump/key injection + deterministic transcript | Met on arm64 and x86_64 |
| all four targets build and boot | Met in CI |
| docs/ADRs/metrics updated | Met |
| visual stack ported to x86_64 | Met; virtio-pci (polling at acceptance; INTx/PIC in ADR-0058) |

**M4a is accepted.** M4b storage work may start; it was not started in this
round.

## Accepted limitations

1. **x86_64 completion is polled.** There is no PCI/MSI/IOAPIC interrupt
   framework. The capability boundary is unchanged, but CPU time is spent
   polling and the device IRQ wait syscall is not a real x86_64 interrupt wait.
   This is a performance debt to revisit before performance gate acceptance.
2. **Init is the device manager.** ADR-0050's accepted M4a scope kept the
   device manager in init. A separate restartable manager service remains future
   work. If a standalone manager is required, it is a scope extension beyond
   this acceptance.
3. **Limited visual UI.** One 640x480 surface and terminal; keyboard EV_KEY and
   ASCII only; no mouse/touch, resize, compositor, Unicode, text selection, or
   multi-screen scrollback history. QMP `keys` does not synthesize shift.
4. **Limited PCI scope.** Firmware-assigned modern BAR4 only; no hotplug, IOMMU,
   legacy I/O BAR, MSI-X, or general PCI bus/bridge resource assignment.
5. **Architecture smoke asymmetry.** x86_64 has init/shell/visual smokes but not
   exec-smoke; some SMP/user/AP smokes remain arm64-only, as documented in the
   CI matrix.

## Evidence

- Final `make ci`: exit 0 in 56 s (incremental), 0 warnings, 105 host tests
  (26 ABI + 79 kernel-core), four kernel builds, 133 `capax-smoke: OK` results.
- Arm64: `m4a-probe-smoke`, `m4a-display-smoke`, `m4a-input-smoke`,
  `m4a-terminal-smoke`, `init-smoke`, `shell-smoke`, `exec-smoke`.
- x86_64: `init-smoke-x86_64`, `shell-smoke-x86_64`,
  `m4a-probe-smoke-x86_64`, `m4a-display-smoke-x86_64`,
  `m4a-input-smoke-x86_64`, `m4a-terminal-smoke-x86_64`.
- QMP 640x480 screenshots for both arm64 and x86_64 terminal paths; QMP
  key-injection transcripts for both.
- No M4b storage, network, POSIX, or kernel framebuffer work is part of this
  acceptance.

## Post-acceptance remediation (2026-12-18)

The acceptance remains valid; the following post-acceptance changes address
the main accepted limitations:

1. **x86_64 completion:** PCI INTx through the legacy 8259 PIC replaces normal
   polling, with shared-line handling for the QEMU GPU/input line (ADR-0058).
   MSI-X/IOAPIC remains future work.
2. **Device manager:** A separate `device-manager` service owns the
   DeviceDirectory and exclusive claims; init retains mapping/probing/class
   policy. It is one-shot, not restartable (ADR-0059).
3. **Terminal UI:** Eight-screen scrollback with PageUp/PageDown and QMP Shift
   chords for uppercase/punctuation (ADR-0060). Mouse/compositor/Unicode and
   multi-terminal remain out of scope.
4. **x86_64 exec:** Native `SYSCALL_EXEC` and `exec-smoke-x86_64` (ADR-0061).
5. **M4a status:** M4a remains accepted; M4b storage has not started.
