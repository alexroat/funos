# ADR-0008: User-space module layering and the first visual stack

- Status: Accepted
- Date: 2026-12-16
- Scope: M3/M4 user-space services and the first user-visible shell

## Context

M1 provides only a kernel serial banner. The first usable user interface should
be a shell, but there is no user mode, init, IPC, display service, or input
service yet. QEMU's current direct-boot handoffs do not supply a linear
framebuffer. The project also requires drivers and OS policy in user space,
native APIs that are not POSIX-shaped, and a clean separation between
device-specific code and higher-level interfaces.

The tempting shortcut is to draw to a framebuffer from the kernel and add a
Linux-style device/driver layer. Both would violate the architecture and make
the later compatibility and driver work harder.

## Decision

### Layers and module boundaries

1. The layering is: **kernel mechanisms -> device-facing drivers -> class
   services and typed APIs -> native applications**. An optional POSIX
   personality/libc sits above the same class services; it is not below them.
2. Interfaces are **class-specific** (`Block`, `Display`, `Input`, `Terminal`,
   `Net`, `Fs`, later `Audio`), not a universal device HAL. Each interface is
   typed, asynchronous, capability-based, timeout-aware, and exposes only what
   clients need.
3. Device-specific knowledge stays in the driver. Class services never expose
   virtqueue layout, MMIO, IRQ numbers, or controller registers.
4. A driver and its class service may be co-located in one process; the
   interface boundary is mandatory, a process boundary is not. Extra hops are
   added only when isolation or measured scalability justifies them.
5. Large buffers cross interfaces as capabilities/shared memory, not by copying
   through control messages. Small control messages remain inline.

### First modules

- **init**: manifest-driven bootstrap, capabilities, spawn, restart policy.
- **device manager**: resource graph and capability bundles (ADR-0006); a
  manifest is acceptable for known QEMU devices before full discovery.
- **VirtIO transport**: shared PCI/MMIO queue handling for the first driver
  family.
- **console service**: a minimal manifest-driven character console and native
  text shell. This is the first shell, deliberately without graphics.
- **display service + virtio-gpu driver**: 2D scanout, surfaces, buffer mapping,
  damage/commit; no 3D, no GPU acceleration.
- **input service + virtio-input driver**: keyboard first, one seat/focus.
- **terminal service**: glyph rendering, cursor, scrollback, keyboard-to-text
  mapping, and terminal sessions. The shell receives a terminal handle, not the
  framebuffer or raw keyboard events.
- **block/fs** and **net**: after the visual stack; see the milestone plan.

### First visual stack

The first visual target is a **single full-screen terminal with a native Rust
shell**, not a desktop:

- QEMU with `virtio-gpu` 2D and `virtio-input` keyboard (PCI on x86, MMIO on
  ARM `virt`), one virtual display and one fullscreen surface.
- Software glyph blitting with an embedded bitmap font (ASCII first). No
  FreeType, fontconfig, Unicode-wide coverage, compositor, window manager,
  mouse, touch, audio, or video decoding.
- Display/input drivers are user-space services. The display service is the
  only owner of the scanout buffer; applications only receive surfaces or, via
  the terminal service, terminal sessions.
- The display service API is surface-oriented from the start so a compositor
  can later sit above it, but no compositor is built for this milestone.
- A test path must run headless: QEMU with a display device and QMP
  `screendump`/key injection, plus a deterministic text transcript where
  practical. A local window is for humans, not the CI source of truth.

### POSIX and library reuse

- POSIX, musl/libc and the C/C++ runtime are optional and sit above the native
  class services (ADR-0007). Native modules never depend on them.
- Native services and drivers are Rust. Reused Rust libraries (for example
  smoltcp in the network service) must not dictate OS-facing interfaces;
  C/C++ libraries are reused through the compatibility layer.
- POSIX applications use the terminal/serial streams and the shared native
  filesystem/network services, never raw display, input, block, or NIC devices.

## Consequences

- M4 is split into M4a (visual stack), M4b (storage), M4c (network); the visual
  stack precedes storage and network, while the first text shell lands with M3.
- VirtIO transport, device manager, and display/input drivers are needed before
  a framebuffer shell exists; no kernel video driver is added.
- The terminal service is reusable for a later POSIX pty front end without
  rewriting display/input.
- Driver and service APIs must be designed with zero-copy capabilities from the
  start; a copy-heavy interface would be rejected as an architectural mistake.
