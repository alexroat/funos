//! Boot handoff normalization.
//!
//! Each protocol parser is responsible for its own bounds checks. Only the
//! entry points in this module touch raw bootloader pointers, and they are
//! `unsafe` to make the boot contract explicit at the call site.

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod acpi;
#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    not(all(target_arch = "arm", feature = "board-h3"))
))]
mod fdt;
#[cfg(target_arch = "x86")]
mod multiboot1;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod multiboot2;
#[cfg(target_arch = "x86_64")]
mod pvh;

#[cfg(not(all(target_arch = "arm", feature = "board-h3")))]
use capax_abi::Arch;
#[cfg(not(all(target_arch = "arm", feature = "board-h3")))]
use capax_abi::BootInfo;

#[cfg(target_arch = "x86_64")]
/// Parse the x86_64 handoff. Multiboot2 is selected by the magic value in EAX
/// and PVH by the magic value in the start_info structure passed in EBX.
///
/// # Safety
///
/// `magic`/`info_addr` must be the register values supplied by the bootloader,
/// and `info_addr` must point to the corresponding readable boot structure.
pub unsafe fn parse_x86_64(magic: u32, info_addr: u64) -> BootInfo {
    if magic == multiboot2::MAGIC {
        // SAFETY: Multiboot2's magic value in EAX guarantees the EBX pointer is
        // a valid Multiboot2 information structure under the boot contract.
        return unsafe { multiboot2::parse(info_addr, Arch::X86_64) };
    }

    if info_addr != 0 {
        // SAFETY: EBX is the bootloader-supplied start_info pointer. Reading its
        // first word is allowed for both PVH and an unknown handoff; it is the
        // only probe performed before committing to a parser.
        let start_magic = u32::from_le(unsafe { (info_addr as *const u32).read_unaligned() });
        if start_magic == pvh::MAGIC {
            // SAFETY: the magic confirms a PVH start_info structure, and the
            // remaining pointers are bootloader supplied.
            return unsafe { pvh::parse(info_addr) };
        }
    }

    BootInfo::new(Arch::X86_64, capax_abi::BootProtocol::Unknown)
}

#[cfg(target_arch = "x86")]
/// Parse the x86_32 handoff. QEMU supplies Multiboot1; a Multiboot2 loader
/// supplies its own magic value.
///
/// # Safety
///
/// `magic`/`info_addr` must be the register values supplied by the bootloader,
/// and `info_addr` must point to the corresponding readable boot structure.
pub unsafe fn parse_x86_32(magic: u32, info_addr: u64) -> BootInfo {
    if magic == multiboot2::MAGIC {
        // SAFETY: Multiboot2's magic value in EAX guarantees a valid info block
        // at the EBX pointer.
        return unsafe { multiboot2::parse(info_addr, Arch::X86_32) };
    }
    if magic == multiboot1::MAGIC {
        // SAFETY: Multiboot1's magic value in EAX guarantees a valid info block
        // at the EBX pointer.
        return unsafe { multiboot1::parse(info_addr, Arch::X86_32) };
    }
    BootInfo::new(Arch::X86_32, capax_abi::BootProtocol::Unknown)
}

#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    not(all(target_arch = "arm", feature = "board-h3"))
))]
/// Parse the ARM direct-boot handoff: a device tree pointer.
///
/// # Safety
///
/// `dtb_addr` must be the bootloader-supplied device tree pointer, or zero if
/// no DTB was supplied.
pub unsafe fn parse_arm(dtb_addr: u64, arch: Arch) -> BootInfo {
    if dtb_addr == 0 {
        return BootInfo::new(arch, capax_abi::BootProtocol::Unknown);
    }
    // SAFETY: ARM direct boot supplies a readable device tree blob at this
    // address; the parser bounds its reads using the blob header.
    unsafe { fdt::parse(dtb_addr, arch) }
}
