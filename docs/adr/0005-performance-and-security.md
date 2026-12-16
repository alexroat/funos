# ADR-0005: Performance and security as first-class gates

- Status: Accepted
- Date: 2026-12-16
- Scope: Cross-cutting kernel, native services, roadmap

## Context

The project's primary goals include strict isolation, a small kernel, minimal
copies/context switches, and explicit performance budgets. These properties are
difficult to retrofit after an ABI or memory model is in use. The M1 bootstrap
intentionally has no user mode and uses temporary identity mappings; that is
useful for bringing up serial output and normalized boot data, but it is not a
security boundary. Recent direction makes performance and security explicit
priorities for every following milestone.

## Decision

1. **Correctness first, then security, then measured performance.** When
   security and a performance shortcut conflict, security wins unless a
   documented ADR explains the trade-off.
2. **Security is an exit gate, not a later hardening pass.** M2 must remove the
   M1 identity map from the final address-space design and establish W^X,
   guard pages, user/kernel separation, and fault containment before user mode
   is considered useful. Capability checks happen on every syscall; user
   pointers/lengths are validated; user-controlled input never panics the
   kernel.
3. **Least authority by construction.** Drivers get only the MMIO, IRQ, DMA,
   bus, clock/reset, and IOMMU capabilities they need. No ambient physical
   memory access. Without an IOMMU, bus-master drivers are explicitly trusted
   and documented; IOMMU support narrows that later.
4. **Data path discipline.** Small control messages inline (<=64 bytes), bulk
   data through shared-memory rings, coalesced IRQ notifications, bounded
   queues, and no kernel heap allocation in hot paths. Servers are event-loop
   based; no thread-per-request or busy-wait by default.
5. **Measure before optimizing.** Boot time, image size, IPC round trip,
   context switches/copies per block operation and packet, block throughput,
   and fork/exec/pthread costs are tracked. Baselines and regressions are
   recorded in `docs/metrics.md`. Timing assertions in CI must be robust or
   left to reporting.
6. **Temporary M1 debt is explicit.** M1 x86_64/x86_32 use an identity map (or
   no paging at all), ARM boots with the MMU off, and there is no user mode.
   These images are for boot bring-up and must not be treated as isolated.
   M2 acceptance includes removing the bootstrap mapping from the normal
   address-space model.

## Consequences

- Security-critical mechanisms (W^X, capability validation, fault containment,
  DMA scoping) are delivered before broad service work.
- Performance changes require evidence (measurement, A/B numbers, or a clear
  structural reason) and the small-kernel/small-image budgets remain hard
  limits.
- M1 metrics are bootstrap baselines, not representative IPC/I/O benchmarks.
- Early milestones may be smaller in feature count than a functional-first
  plan, because the security boundary takes priority.
