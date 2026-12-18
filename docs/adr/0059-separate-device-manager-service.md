# ADR-0059: Separate user-space device-manager service

- Status: Accepted (2026-12-18)
- Date: 2026-12-18
- Scope: Separate the DeviceDirectory/claim authority from the init supervisor
- Related: ADR-0050, ADR-0056, ADR-0057

## Context

M4a accepted init as the bootstrap device manager: it held the DeviceDirectory,
performed exclusive `device_claim`, mapped devices, identified VirtIO device
ids, and handed Device capabilities to display/input. ADR-0050 noted that a
separate restartable manager belonged with later driver/service work. The M4a
remediation goal split that responsibility out of init.

## Decision

1. **New user-space service.** Add `funos-device-manager` (`user/device-manager`)
   and include it in the arm64 and x86_64 initrds. Init spawns it with two
   freshly-created endpoints in bootstrap slots 0 and 1 (request, reply).
2. **Directory transfer.** Init retains its bootstrap DeviceDirectory capability
   only long enough to transfer it, with `endpoint_send_cap_blocking`, into the
   request endpoint. The manager receives it with `endpoint_recv_cap_blocking`
   and now owns the directory. Init no longer enumerates or claims devices.
3. **Claim/transfer protocol.** The manager sends a normal count message on the
   reply endpoint, then for each device performs the exclusive `device_claim`
   and transfers the Device capability on the reply endpoint. Init receives the
   count, then receives that many capability-bearing messages. Request and reply
   are separate endpoints because a normal receive cannot consume an endpoint
   head that still carries a capability; separating them avoids the init/manager
   race that would otherwise return `NotSupported`.
4. **Init keeps policy.** Init maps each received Device capability, calls
   `device_info`, rejects device pages as ordinary syscall buffers, exercises the
   non-blocking IRQ wait/ack, identifies GPU/input (MMIO DeviceID or PCI
   description), and hands the capabilities to display/input. The manager owns
   allocation; init still owns device class policy and probing.
5. **Lifecycle.** The manager sends its count/device capabilities, exits 0, and
   init waits for it and reaps it. The manager is a one-shot allocation service.
   It is not yet a persistent/restartable service; ADR-0050's restartable
   manager remains future work.

## Verification

- arm64 and x86_64 init-smoke assert `funos-init: device manager started` and
  `funos-dmanager: ready` before `funos-init: device probe done`.
- x86_64 m4a probe/display/input/terminal and arm64 M4a smokes still find GPU and
  input through the transferred Device capabilities.
- `make ci`: exit 0, 136 smoke OK results, all four kernel builds; see ADR-0058
  for the final CI run.

## Limits

- One-shot, non-restartable manager. DeviceDirectory ownership is transferred;
  init does not retain a duplicate for a future restart.
- Device class identification and policy remain in init; the manager currently
  performs enumeration/claim/capability transfer, not class-specific policy.
- No hotplug; the BootInfo device table is static after boot.
