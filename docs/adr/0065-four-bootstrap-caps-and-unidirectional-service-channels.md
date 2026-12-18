# ADR-0065: Four bootstrap capabilities and unidirectional service channels

- Status: Accepted milestone (2026-12-18)
- Date: 2026-12-18
- Scope: process bootstrap ABI and service-to-service RPC
- Related: ADR-0013, ADR-0015, ADR-0059, ADR-0064

## Context

M4b needs several independent service conversations: the filesystem talks to the
block service, the shell talks to the filesystem, and the terminal has to pass
the filesystem channels to the shell. The first implementation used one shared
endpoint for both directions of a conversation. In capax an endpoint has one
receive queue, so a service that sends a request and then waits for a reply can
dequeue its own request. The M4b.2 mount failed exactly this way: the filesystem
service received its own `MSG_BLOCK_ATTACH` capability message and could not
continue.

The device-manager remediation (ADR-0059) already used separate request and
reply endpoints. M4b applies that rule to every new RPC pair.

## Decision

1. Extend the bootstrap capability contract from two to four fixed handles:
   `BOOTSTRAP_CAP0=0x8001`, `CAP1=0x8002`, `CAP2=0x8003`, `CAP3=0x8004`.
   The process cap table reserves slots 1..4 on creation. `SYSCALL_SPAWN` takes
   pointer, length, cap0, cap1, cap2 and cap3; the runtime exposes a four-cap
   spawn helper and syscall6 (arm64 x5, x86_64 r9). Services that need fewer
   caps pass zero for unused slots; existing two-cap services are unchanged.
2. Every RPC conversation uses two endpoints: a **request** endpoint whose
   receiver is the server and a **reply** endpoint whose receiver is the client.
   The two endpoints are passed to the participants as separate capabilities;
   neither side receives on the endpoint it sends on.
3. The M4b.2 capability graph is:

   | Service | cap0 | cap1 | cap2 | cap3 |
   |---|---|---|---|---|
   | block | Device | block request | block reply | - |
   | filesystem | block request | block reply | fs request | fs reply |
   | terminal | input events | display control | fs request | fs reply |
   | shell | console/terminal output | console/terminal input | fs request | fs reply |

   Init owns the peer capabilities and passes them at spawn. The terminal
   forwards its fs caps to the shell. The display/input services keep their
   existing two-cap contracts.
4. File contents use a one-page shared-memory capability created by the
   filesystem service and duplicated to the block service and the shell. The
   block service copies between that shared page and its own queue DMA page, so
   it still needs only one DMA mapping. The shared page is not a filesystem
   syscall or a kernel-side file API.

## Consequences

- Request/reply order is unambiguous: a sender can block waiting for its reply
  without consuming its own request. Services own only the channels they need.
- The bootstrap cap slots are fixed; a service needing more than four
  capabilities must receive extra capabilities through an explicit capability
  transfer or a future startup-bundle design.
- The ABI change touched the kernel, runtime, init, block, filesystem, terminal,
  and shell. All baseline targets still build and boot; x86_64 and arm64
  init/shell tests and the H3 arm32 smoke pass.
- Capabilities are not yet narrowed per direction when handed to a service
  (the endpoint caps retain the creator rights except MANAGE/TRANSFER); a later
  hardening pass can duplicate send-only/receive-only rights.

## Evidence

- Filesystem mount and shell file commands on QEMU arm64 virt.
- Final `make ci` for M4b.2: exit 0 in 231.1 s (full rebuild), 0 warnings,
  105 host tests, 140 smoke OK results.
