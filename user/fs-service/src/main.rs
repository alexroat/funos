//! Filesystem service backed by a standard FAT32 volume (fatfs crate).
//!
//! The service keeps the Capax FS protocol (paths, file descriptors, shared
//! page) but no proprietary on-disk format. FAT long file names (LFN) are
//! enabled with a small in-service heap; the image is created/prepared by
//! tools/fat32.py and is readable by Linux, BSD and Windows.
//!
//! Disk I/O is implemented as a seekable byte stream over the block service.
//! Request/reply messages still use the shared page: path bytes at offset 2048
//! and file data at offset 0.

#![no_std]
#![no_main]
#![feature(alloc_error_handler)]

extern crate alloc;

use alloc::sync::Arc;
use ext4_rs::{BlockDevice, Ext4, Ext4InodeRef, FileAttr, InodeFileType};

const HEAP_SIZE: usize = 256 * 1024;
const HEAP_ALIGN: usize = 16;
const HEAP_HEADER: usize = 32;

#[repr(align(16))]
#[allow(dead_code)]
struct HeapStorage([u8; HEAP_SIZE]);

static mut HEAP_STORAGE: HeapStorage = HeapStorage([0; HEAP_SIZE]);
static mut HEAP_FREE: usize = 0;

#[repr(C)]
struct HeapBlock {
    size: usize,
    next: usize,
}

struct Heap;

// The filesystem service is single-threaded; the trait still requires Sync.
unsafe impl Sync for Heap {}

unsafe fn heap_init() {
    let base = core::ptr::addr_of_mut!(HEAP_STORAGE) as *mut u8 as usize;
    let aligned = (base + HEAP_ALIGN - 1) & !(HEAP_ALIGN - 1);
    let block = aligned as *mut HeapBlock;
    (*block).size = HEAP_SIZE - (aligned - base);
    (*block).next = 0;
    HEAP_FREE = aligned;
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > HEAP_ALIGN {
            return core::ptr::null_mut();
        }
        let size = core::cmp::max(layout.size(), 1);
        let mut needed = HEAP_HEADER + size;
        needed = (needed + HEAP_ALIGN - 1) & !(HEAP_ALIGN - 1);
        if HEAP_FREE == 0 {
            heap_init();
        }
        let mut previous = 0usize;
        let mut current = HEAP_FREE;
        while current != 0 {
            let block = current as *mut HeapBlock;
            if (*block).size >= needed {
                let next = (*block).next;
                if (*block).size - needed >= HEAP_HEADER + HEAP_ALIGN {
                    let remainder = current + needed;
                    let remainder_block = remainder as *mut HeapBlock;
                    (*remainder_block).size = (*block).size - needed;
                    (*remainder_block).next = next;
                    if previous == 0 {
                        HEAP_FREE = remainder;
                    } else {
                        (*(previous as *mut HeapBlock)).next = remainder;
                    }
                    (*block).size = needed;
                } else if previous == 0 {
                    HEAP_FREE = next;
                } else {
                    (*(previous as *mut HeapBlock)).next = next;
                }
                (*block).next = 0;
                return (current + HEAP_HEADER) as *mut u8;
            }
            previous = current;
            current = (*block).next;
        }
        core::ptr::null_mut()
    }

    unsafe fn dealloc(&self, pointer: *mut u8, _layout: Layout) {
        if pointer.is_null() {
            return;
        }
        let block_start = pointer as usize - HEAP_HEADER;
        let block = block_start as *mut HeapBlock;
        let size = (*block).size;
        let mut previous = 0usize;
        let mut current = HEAP_FREE;
        while current != 0 && current < block_start {
            previous = current;
            current = (*(current as *mut HeapBlock)).next;
        }
        (*block).next = current;
        if previous == 0 {
            HEAP_FREE = block_start;
        } else {
            (*(previous as *mut HeapBlock)).next = block_start;
        }
        if current != 0 && block_start + size == current {
            (*block).size += (*(current as *mut HeapBlock)).size;
            (*block).next = (*(current as *mut HeapBlock)).next;
        }
        if previous != 0 && previous + (*(previous as *mut HeapBlock)).size == block_start {
            (*(previous as *mut HeapBlock)).size += (*block).size;
            (*(previous as *mut HeapBlock)).next = (*block).next;
        }
    }
}

use core::alloc::{GlobalAlloc, Layout};

#[global_allocator]
static HEAP_ALLOCATOR: Heap = Heap;

#[alloc_error_handler]
fn allocation_failed(_layout: Layout) -> ! {
    send_bytes(b"capax-fs: out of memory\n");
    loop {}
}

use capax_runtime as rt;
use core_io::{Read, Seek, SeekFrom, Write};

static START: &[u8] = b"capax-fs: start\n";
static READY: &[u8] = b"capax-fs: ready\n";
static MOUNTED: &[u8] = b"capax-fs: mounted\n";
static FAILED: &[u8] = b"capax-fs: failed\n";

const SECTOR: usize = 512;
const MAX_PATH: usize = 255;
const MAX_NAME: usize = 255;
const MAX_INLINE_NAME: usize = 52;
const MAX_NAME_CHUNK: usize = 44;
const MAX_FDS: usize = 32;
const MAX_FD_PATH: usize = 255;
const O_RDONLY: u32 = 0;
const O_WRONLY: u32 = 1;
const O_ACCMODE: u32 = 3;
const O_CREAT: u32 = 0x40;
const O_EXCL: u32 = 0x80;
const O_TRUNC: u32 = 0x200;
const O_APPEND: u32 = 0x400;
const MODE_FILE: u32 = 0o100644;
const MODE_DIR: u32 = 0o040755;

#[derive(Clone, Copy)]
struct Fd {
    path: [u8; MAX_FD_PATH],
    path_len: usize,
    offset: u32,
    flags: u32,
    used: bool,
    block_device: bool,
}

static mut FDS: [Fd; MAX_FDS] = [Fd {
    path: [0; MAX_FD_PATH],
    path_len: 0,
    offset: 0,
    flags: 0,
    used: false,
    block_device: false,
}; MAX_FDS];
static mut CWD: [u8; MAX_PATH + 1] = [0; MAX_PATH + 1];
static mut CWD_LEN: usize = 1;
static mut SHARED_VA: u64 = 0;
static mut BLOCK_REQUEST: u32 = 0;
static mut BLOCK_REPLY: u32 = 0;
static mut DATA: [u8; SECTOR] = [0; SECTOR];
static mut FS: Option<fatfs::FileSystem<Disk>> = None;
static mut EXT4: Option<Ext4> = None;
static mut IS_EXT4: bool = false;

const SECTOR_CACHE_SLOTS: usize = 16;

struct Disk {
    position: u64,
    cache: [[u8; SECTOR]; SECTOR_CACHE_SLOTS],
    tags: [u32; SECTOR_CACHE_SLOTS],
    valid: [bool; SECTOR_CACHE_SLOTS],
    next_evict: usize,
}

impl Disk {
    fn load_sector(&mut self, sector: u32) -> Option<usize> {
        let mut index = 0usize;
        while index < SECTOR_CACHE_SLOTS {
            if self.valid[index] && self.tags[index] == sector {
                return Some(index);
            }
            index += 1;
        }
        let slot = self.next_evict;
        self.next_evict = (self.next_evict + 1) % SECTOR_CACHE_SLOTS;
        if !read_sector(sector, &mut self.cache[slot]) {
            self.valid[slot] = false;
            return None;
        }
        self.tags[slot] = sector;
        self.valid[slot] = true;
        Some(slot)
    }
}

fn shared() -> &'static mut [u8; 4096] {
    unsafe { &mut *(SHARED_VA as *mut [u8; 4096]) }
}
fn data_buf() -> &'static mut [u8; SECTOR] {
    unsafe { &mut *core::ptr::addr_of_mut!(DATA) }
}
fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}
fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
}
fn io_error() -> core_io::Error {
    core_io::Error::new(core_io::ErrorKind::Other, "capax block device")
}

fn block_io(tag: u32, sector: u32) -> bool {
    let mut message = rt::Message::new(tag);
    message.words[0] = sector;
    message.len = 1;
    if rt::endpoint_send_blocking(unsafe { BLOCK_REQUEST }, &message).is_err() {
        return false;
    }
    match rt::endpoint_recv_blocking(unsafe { BLOCK_REPLY }) {
        Ok(reply) => reply.tag == rt::MSG_BLOCK_DONE && reply.words[0] == 0,
        Err(_) => false,
    }
}

fn read_sector(sector: u32, out: &mut [u8; SECTOR]) -> bool {
    if !block_io(rt::MSG_BLOCK_READ, sector) {
        return false;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < SECTOR {
        out[index] = sh[index];
        index += 1;
    }
    true
}

fn write_sector(sector: u32, input: &[u8; SECTOR]) -> bool {
    let sh = shared();
    let mut index = 0usize;
    while index < SECTOR {
        sh[index] = input[index];
        index += 1;
    }
    block_io(rt::MSG_BLOCK_WRITE, sector)
}

impl Read for Disk {
    fn read(&mut self, buf: &mut [u8]) -> core_io::Result<usize> {
        let mut done = 0usize;
        while done < buf.len() {
            let sector = (self.position / SECTOR as u64) as u32;
            let within = (self.position % SECTOR as u64) as usize;
            let slot = match self.load_sector(sector) {
                Some(slot) => slot,
                None => return Err(io_error()),
            };
            let available = SECTOR - within;
            let wanted = buf.len() - done;
            let amount = if wanted < available {
                wanted
            } else {
                available
            };
            buf[done..done + amount].copy_from_slice(&self.cache[slot][within..within + amount]);
            self.position += amount as u64;
            done += amount;
        }
        Ok(done)
    }
}

impl Write for Disk {
    fn write(&mut self, buf: &[u8]) -> core_io::Result<usize> {
        let mut done = 0usize;
        while done < buf.len() {
            let sector = (self.position / SECTOR as u64) as u32;
            let within = (self.position % SECTOR as u64) as usize;
            let slot = match self.load_sector(sector) {
                Some(slot) => slot,
                None => return Err(io_error()),
            };
            let available = SECTOR - within;
            let wanted = buf.len() - done;
            let amount = if wanted < available {
                wanted
            } else {
                available
            };
            self.cache[slot][within..within + amount].copy_from_slice(&buf[done..done + amount]);
            if !write_sector(sector, &self.cache[slot]) {
                self.valid[slot] = false;
                return Err(io_error());
            }
            self.position += amount as u64;
            done += amount;
        }
        Ok(done)
    }

    fn flush(&mut self) -> core_io::Result<()> {
        Ok(())
    }
}

impl Seek for Disk {
    fn seek(&mut self, pos: SeekFrom) -> core_io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(value) => value as i128,
            SeekFrom::Current(delta) => self.position as i128 + delta as i128,
            SeekFrom::End(_) => {
                return Err(core_io::Error::new(
                    core_io::ErrorKind::InvalidInput,
                    "end seek on raw volume",
                ));
            }
        };
        if next < 0 {
            return Err(core_io::Error::new(
                core_io::ErrorKind::InvalidInput,
                "negative volume seek",
            ));
        }
        self.position = next as u64;
        Ok(self.position)
    }
}

fn filesystem() -> Option<&'static fatfs::FileSystem<Disk>> {
    unsafe { FS.as_ref() }
}

fn is_ext4() -> bool {
    unsafe { IS_EXT4 }
}

fn ext4fs() -> Option<&'static Ext4> {
    unsafe { EXT4.as_ref() }
}

fn ext4fs_mut() -> Option<&'static mut Ext4> {
    unsafe { EXT4.as_mut() }
}

const EXT4_SECTOR_SLOTS: usize = 64;
static mut EXT4_SECTOR_CACHE: [[u8; SECTOR]; EXT4_SECTOR_SLOTS] = [[0; SECTOR]; EXT4_SECTOR_SLOTS];
static mut EXT4_SECTOR_TAGS: [u32; EXT4_SECTOR_SLOTS] = [0; EXT4_SECTOR_SLOTS];
static mut EXT4_SECTOR_VALID: [bool; EXT4_SECTOR_SLOTS] = [false; EXT4_SECTOR_SLOTS];
static mut EXT4_SECTOR_NEXT: usize = 0;

fn ext4_read_cached_sector(sector: u32, out: &mut [u8; SECTOR]) -> bool {
    unsafe {
        let mut index = 0usize;
        while index < EXT4_SECTOR_SLOTS {
            if EXT4_SECTOR_VALID[index] && EXT4_SECTOR_TAGS[index] == sector {
                out.copy_from_slice(&EXT4_SECTOR_CACHE[index]);
                return true;
            }
            index += 1;
        }
        let slot = EXT4_SECTOR_NEXT;
        EXT4_SECTOR_NEXT = (EXT4_SECTOR_NEXT + 1) % EXT4_SECTOR_SLOTS;
        if !read_sector(sector, &mut EXT4_SECTOR_CACHE[slot]) {
            EXT4_SECTOR_VALID[slot] = false;
            return false;
        }
        EXT4_SECTOR_TAGS[slot] = sector;
        EXT4_SECTOR_VALID[slot] = true;
        out.copy_from_slice(&EXT4_SECTOR_CACHE[slot]);
        true
    }
}

fn ext4_write_cached_sector(sector: u32, input: &[u8; SECTOR]) -> bool {
    if !write_sector(sector, input) {
        return false;
    }
    unsafe {
        let mut index = 0usize;
        while index < EXT4_SECTOR_SLOTS {
            if EXT4_SECTOR_VALID[index] && EXT4_SECTOR_TAGS[index] == sector {
                EXT4_SECTOR_CACHE[index] = *input;
                return true;
            }
            index += 1;
        }
    }
    true
}

struct Ext4Disk;

impl BlockDevice for Ext4Disk {
    fn read_offset(&self, offset: usize) -> alloc::vec::Vec<u8> {
        let mut out = alloc::vec![0u8; ext4_rs::BLOCK_SIZE];
        let mut done = 0usize;
        while done < out.len() {
            let position = offset + done;
            let sector = (position / SECTOR) as u32;
            let within = position % SECTOR;
            let mut buffer = [0u8; SECTOR];
            if !ext4_read_cached_sector(sector, &mut buffer) {
                break;
            }
            let amount = core::cmp::min(SECTOR - within, out.len() - done);
            out[done..done + amount].copy_from_slice(&buffer[within..within + amount]);
            done += amount;
        }
        out
    }

    fn write_offset(&self, offset: usize, data: &[u8]) {
        let mut done = 0usize;
        while done < data.len() {
            let position = offset + done;
            let sector = (position / SECTOR) as u32;
            let within = position % SECTOR;
            let mut buffer = [0u8; SECTOR];
            if !read_sector(sector, &mut buffer) {
                return;
            }
            let amount = core::cmp::min(SECTOR - within, data.len() - done);
            buffer[within..within + amount].copy_from_slice(&data[done..done + amount]);
            if !ext4_write_cached_sector(sector, &buffer) {
                return;
            }
            done += amount;
        }
    }
}

fn ext4_present() -> bool {
    let mut sector = [0u8; SECTOR];
    if !read_sector(2, &mut sector) {
        return false;
    }
    sector[56] == 0x53 && sector[57] == 0xef
}

fn ext4_resolve(relative: &str) -> Option<u32> {
    let fs = ext4fs()?;
    let mut inode = 2u32;
    let mut components = relative.split('/');
    while let Some(component) = components.next() {
        if component.is_empty() {
            continue;
        }
        let attr = fs.fuse_lookup(inode as u64, component).ok()?;
        inode = attr.ino as u32;
    }
    Some(inode)
}

fn ext4_attr(relative: &str) -> Option<FileAttr> {
    let fs = ext4fs()?;
    let inode = ext4_resolve(relative)?;
    fs.fuse_getattr(inode as u64).ok()
}

fn ext4_parent_name(relative: &str) -> Option<(u64, &str)> {
    if relative.is_empty() {
        return None;
    }
    let bytes = relative.as_bytes();
    let mut split = bytes.len();
    while split > 0 && bytes[split - 1] != b'/' {
        split -= 1;
    }
    let name = &relative[split..];
    if name.is_empty() {
        return None;
    }
    let parent_path = if split == 0 {
        ""
    } else {
        &relative[..split - 1]
    };
    let parent = ext4_resolve(parent_path)?;
    Some((parent as u64, name))
}

fn ext4_truncate(inode: u32) -> bool {
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let mut reference: Ext4InodeRef = fs.get_inode_ref(inode);
    fs.truncate_inode(&mut reference, 0).is_ok()
}

fn ext4_allocate_fd(relative: &str, flags: u32) -> Option<u32> {
    let bytes = relative.as_bytes();
    if bytes.len() > MAX_FD_PATH {
        return None;
    }
    let mut path = [0u8; MAX_FD_PATH];
    let mut index = 0usize;
    while index < bytes.len() {
        path[index] = bytes[index];
        index += 1;
    }
    let mut slot = 0usize;
    while slot < MAX_FDS {
        if !unsafe { FDS[slot].used } {
            unsafe {
                FDS[slot] = Fd {
                    path,
                    path_len: bytes.len(),
                    offset: 0,
                    flags,
                    used: true,
                    block_device: false,
                };
            }
            return Some(slot as u32);
        }
        slot += 1;
    }
    None
}

fn ext4_list_dir(fs_reply: u32, absolute: &[u8]) -> bool {
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let inode = match ext4_resolve(relative) {
        Some(value) => value,
        None => return false,
    };
    let attr = match fs.fuse_getattr(inode as u64) {
        Ok(attr) => attr,
        Err(_) => return false,
    };
    if attr.kind != InodeFileType::S_IFDIR {
        return false;
    }
    let entries = match fs.fuse_readdir(inode as u64, 0, 0) {
        Ok(entries) => entries,
        Err(_) => return false,
    };
    for entry in entries {
        let length = entry.name_len as usize;
        if length == 0 || length > MAX_NAME {
            continue;
        }
        let name = &entry.name[..length];
        if name == b"." || name == b".." {
            continue;
        }
        send_name(fs_reply, name);
    }
    true
}

fn ext4_stat_path(fs_reply: u32, absolute: &[u8]) -> bool {
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    match ext4_attr(relative) {
        Some(attr) => {
            let mode = if attr.kind == InodeFileType::S_IFDIR {
                MODE_DIR
            } else {
                MODE_FILE
            };
            send_stat(fs_reply, 0, mode, attr.size as u32);
            true
        }
        None => {
            send_stat(fs_reply, 1, 0, 0);
            false
        }
    }
}

fn open_block_device(flags: u32) -> Option<u32> {
    if (flags & O_ACCMODE) != O_RDONLY
        || (flags & (O_CREAT | O_EXCL | O_TRUNC | O_APPEND)) != 0
    {
        return None;
    }
    let relative = b"dev/block0";
    let mut path = [0u8; MAX_FD_PATH];
    if relative.len() > MAX_FD_PATH {
        return None;
    }
    path[..relative.len()].copy_from_slice(relative);
    let mut slot = 0usize;
    while slot < MAX_FDS {
        if !unsafe { FDS[slot].used } {
            unsafe {
                FDS[slot] = Fd {
                    path,
                    path_len: relative.len(),
                    offset: 0,
                    flags,
                    used: true,
                    block_device: true,
                };
            }
            return Some(slot as u32);
        }
        slot += 1;
    }
    None
}

fn ext4_open_path(absolute: &[u8], flags: u32) -> Option<u32> {
    let relative = relative_str(absolute)?;
    if relative.is_empty() {
        return None;
    }
    let existing = ext4_resolve(relative);
    if let Some(inode) = existing {
        if (flags & O_CREAT) != 0 && (flags & O_EXCL) != 0 {
            return None;
        }
        let fs = ext4fs()?;
        let attr = fs.fuse_getattr(inode as u64).ok()?;
        if attr.kind == InodeFileType::S_IFDIR {
            return None;
        }
        if (flags & O_TRUNC) != 0 && !ext4_truncate(inode) {
            return None;
        }
    } else {
        if (flags & O_CREAT) == 0 {
            return None;
        }
        let (parent, name) = ext4_parent_name(relative)?;
        let fs = ext4fs_mut()?;
        fs.fuse_create(parent, name, MODE_FILE, 0, flags as i32)
            .ok()?;
    }
    ext4_allocate_fd(relative, flags)
}

fn ext4_fd_read(fs_reply: u32, index: u32, relative: &str, offset: u32, maximum: usize) -> bool {
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let inode = match ext4_resolve(relative) {
        Some(value) => value,
        None => return false,
    };
    let data = match fs.fuse_read(inode as u64, 0, offset as i64, maximum as u32, 0, None) {
        Ok(data) => data,
        Err(_) => return false,
    };
    let amount = core::cmp::min(data.len(), SECTOR);
    if amount > 0 {
        data_buf()[..amount].copy_from_slice(&data[..amount]);
    }
    copy_data_to_shared(amount);
    send_data(fs_reply, amount);
    send_done(fs_reply, 0);
    unsafe {
        FDS[index as usize].offset = offset + amount as u32;
    }
    true
}

fn ext4_fd_write(index: u32, relative: &str, offset: u32, length: usize, flags: u32) -> bool {
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let inode = match ext4_resolve(relative) {
        Some(value) => value,
        None => return false,
    };
    let write_offset = if (flags & O_APPEND) != 0 {
        match ext4_attr(relative) {
            Some(attr) => attr.size as u32,
            None => return false,
        }
    } else {
        offset
    };
    if fs
        .fuse_write(
            inode as u64,
            0,
            write_offset as i64,
            &data_buf()[..length],
            0,
            0,
            None,
        )
        .is_err()
    {
        return false;
    }
    unsafe {
        FDS[index as usize].offset = write_offset + length as u32;
    }
    true
}

fn ext4_read_path(fs_reply: u32, absolute: &[u8]) -> bool {
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let inode = match ext4_resolve(relative) {
        Some(value) => value,
        None => return false,
    };
    let attr = match fs.fuse_getattr(inode as u64) {
        Ok(attr) => attr,
        Err(_) => return false,
    };
    if attr.kind == InodeFileType::S_IFDIR {
        return false;
    }
    let data = match fs.fuse_read(inode as u64, 0, 0, SECTOR as u32, 0, None) {
        Ok(data) => data,
        Err(_) => return false,
    };
    let amount = core::cmp::min(data.len(), SECTOR);
    if amount > 0 {
        data_buf()[..amount].copy_from_slice(&data[..amount]);
    }
    copy_data_to_shared(amount);
    send_data(fs_reply, amount);
    true
}

fn ext4_save_path(absolute: &[u8], length: usize) -> bool {
    if length > SECTOR || !copy_data_from_shared(length) {
        return false;
    }
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    let existing = ext4_resolve(relative);
    if let Some(inode) = existing {
        let fs = match ext4fs() {
            Some(fs) => fs,
            None => return false,
        };
        let attr = match fs.fuse_getattr(inode as u64) {
            Ok(attr) => attr,
            Err(_) => return false,
        };
        if attr.kind == InodeFileType::S_IFDIR {
            return false;
        }
        if !ext4_truncate(inode) {
            return false;
        }
    } else {
        let (parent, name) = match ext4_parent_name(relative) {
            Some(value) => value,
            None => return false,
        };
        let fs = match ext4fs_mut() {
            Some(fs) => fs,
            None => return false,
        };
        if fs
            .fuse_create(parent, name, MODE_FILE, 0, O_CREAT as i32)
            .is_err()
        {
            return false;
        }
    }
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let inode = match ext4_resolve(relative) {
        Some(value) => value,
        None => return false,
    };
    fs.fuse_write(inode as u64, 0, 0, &data_buf()[..length], 0, 0, None)
        .is_ok()
}

fn ext4_mkdir_path(absolute: &[u8]) -> bool {
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    if ext4_resolve(relative).is_some() {
        return false;
    }
    let (parent, name) = match ext4_parent_name(relative) {
        Some(value) => value,
        None => return false,
    };
    let fs = match ext4fs_mut() {
        Some(fs) => fs,
        None => return false,
    };
    fs.fuse_mkdir(parent, name, MODE_DIR, 0).is_ok()
}

fn ext4_chdir_path(absolute: &[u8]) -> bool {
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    match ext4_attr(relative) {
        Some(attr) => attr.kind == InodeFileType::S_IFDIR && set_cwd(absolute),
        None => false,
    }
}

fn ext4_remove_path(absolute: &[u8]) -> bool {
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    let attr = match ext4_attr(relative) {
        Some(attr) => attr,
        None => return false,
    };
    let (parent, name) = match ext4_parent_name(relative) {
        Some(value) => value,
        None => return false,
    };
    if attr.kind == InodeFileType::S_IFDIR {
        match ext4fs_mut() {
            Some(fs) => fs.fuse_rmdir(parent, name).is_ok(),
            None => false,
        }
    } else {
        match ext4fs() {
            Some(fs) => fs.fuse_unlink(parent, name).is_ok(),
            None => false,
        }
    }
}

fn mount() -> bool {
    if ext4_present() {
        let fs = Ext4::open(Arc::new(Ext4Disk));
        unsafe {
            EXT4 = Some(fs);
            IS_EXT4 = true;
        }
        return true;
    }
    let disk = Disk {
        position: 0,
        cache: [[0; SECTOR]; SECTOR_CACHE_SLOTS],
        tags: [0; SECTOR_CACHE_SLOTS],
        valid: [false; SECTOR_CACHE_SLOTS],
        next_evict: 0,
    };
    match fatfs::FileSystem::new(disk, fatfs::FsOptions::new()) {
        Ok(fs) => {
            unsafe {
                FS = Some(fs);
                IS_EXT4 = false;
            }
            true
        }
        Err(_) => false,
    }
}

fn copy_path_from_shared_at(
    length: usize,
    offset: usize,
    out: &mut [u8; MAX_PATH + 1],
) -> Option<usize> {
    if length == 0 || length > MAX_PATH {
        return None;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        out[index] = sh[offset + index];
        index += 1;
    }
    Some(length)
}

fn copy_path_from_shared(message: &rt::Message, out: &mut [u8; MAX_PATH + 1]) -> Option<usize> {
    copy_path_from_shared_at(message.words[0] as usize, rt::FS_PATH_OFFSET, out)
}

fn valid_component(component: &[u8]) -> bool {
    if component.is_empty() || component == b"." || component == b".." {
        return false;
    }
    let mut index = 0usize;
    while index < component.len() {
        let byte = component[index];
        if byte < 0x20
            || byte == b'/'
            || byte == b'\\'
            || byte == b':'
            || byte == b'*'
            || byte == b'?'
            || byte == b'"'
            || byte == b'<'
            || byte == b'>'
            || byte == b'|'
        {
            return false;
        }
        index += 1;
    }
    true
}

fn normalize_path(base: &[u8], input: &[u8], out: &mut [u8; MAX_PATH + 1]) -> Option<usize> {
    let mut length: usize;
    if input.first() == Some(&b'/') {
        out[0] = b'/';
        length = 1;
    } else {
        if base.first() != Some(&b'/') || base.len() > MAX_PATH {
            return None;
        }
        let mut index = 0usize;
        while index < base.len() {
            out[index] = base[index];
            index += 1;
        }
        length = base.len();
    }
    let mut index = 0usize;
    while index < input.len() {
        while index < input.len() && input[index] == b'/' {
            index += 1;
        }
        if index >= input.len() {
            break;
        }
        let start = index;
        while index < input.len() && input[index] != b'/' {
            index += 1;
        }
        let component = &input[start..index];
        if component == b"." {
            continue;
        }
        if component == b".." {
            if length > 1 {
                let mut slash = length;
                while slash > 0 && out[slash - 1] != b'/' {
                    slash -= 1;
                }
                length = if slash <= 1 { 1 } else { slash - 1 };
            }
            continue;
        }
        if component.len() > MAX_NAME || !valid_component(component) {
            return None;
        }
        if length > 1 {
            if length >= MAX_PATH {
                return None;
            }
            out[length] = b'/';
            length += 1;
        }
        if length + component.len() > MAX_PATH {
            return None;
        }
        out[length..length + component.len()].copy_from_slice(component);
        length += component.len();
    }
    Some(length)
}

fn cwd_bytes() -> &'static [u8] {
    unsafe { core::slice::from_raw_parts(core::ptr::addr_of!(CWD) as *const u8, CWD_LEN) }
}

fn set_cwd(path: &[u8]) -> bool {
    if path.is_empty() || path.len() > MAX_PATH {
        return false;
    }
    unsafe {
        let mut index = 0usize;
        while index < path.len() {
            CWD[index] = path[index];
            index += 1;
        }
        CWD_LEN = path.len();
    }
    true
}

fn absolute_path(base: &[u8], input: &[u8], out: &mut [u8; MAX_PATH + 1]) -> Option<usize> {
    normalize_path(base, input, out)
}

fn relative_str(path: &[u8]) -> Option<&str> {
    if path.first() != Some(&b'/') {
        return None;
    }
    core::str::from_utf8(&path[1..]).ok()
}

fn list_dir(fs_reply: u32, absolute: &[u8]) -> bool {
    if is_ext4() {
        return ext4_list_dir(fs_reply, absolute);
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if !relative.is_empty() {
        match lookup_entry(relative) {
            Some((true, _)) => {}
            _ => return false,
        }
    }
    let root = fs.root_dir();
    let directory = if relative.is_empty() {
        root
    } else {
        match root.open_dir(relative) {
            Ok(dir) => dir,
            Err(_) => return false,
        }
    };
    for item in directory.iter() {
        let entry = match item {
            Ok(entry) => entry,
            Err(_) => return false,
        };
        if entry
            .attributes()
            .contains(fatfs::FileAttributes::VOLUME_ID)
        {
            continue;
        }
        let mut name = [0u8; MAX_NAME];
        let length = display_entry_name(&entry, &mut name);
        if length == 0 {
            continue;
        }
        send_name(fs_reply, &name[..length]);
    }
    true
}

fn display_short_name(raw: &[u8], out: &mut [u8; MAX_NAME]) -> usize {
    if raw.is_empty() || raw.len() > 12 || raw.len() > out.len() {
        return 0;
    }
    let mut index = 0usize;
    while index < raw.len() {
        out[index] = lower(raw[index]);
        index += 1;
    }
    raw.len()
}

fn display_entry_name(entry: &fatfs::DirEntry<'_, Disk>, out: &mut [u8; MAX_NAME]) -> usize {
    let raw = entry.short_file_name_as_bytes();
    if raw.is_empty() || raw[0] == b'.' {
        return 0;
    }
    let full = entry.file_name();
    let bytes = full.as_bytes();
    if bytes.len() <= MAX_NAME {
        let mut index = 0usize;
        while index < bytes.len() {
            out[index] = bytes[index];
            index += 1;
        }
        return bytes.len();
    }
    display_short_name(raw, out)
}

fn lower(byte: u8) -> u8 {
    if byte >= b'A' && byte <= b'Z' {
        byte + (b'a' - b'A')
    } else {
        byte
    }
}

fn encode_name(message: &mut rt::Message, name: &[u8]) {
    message.words[0] = name.len() as u32;
    let mut index = 0usize;
    while index < name.len() && index < MAX_INLINE_NAME {
        message.words[1 + index / 4] |= (name[index] as u32) << ((index % 4) * 8);
        index += 1;
    }
}

fn send_done(fs_reply: u32, status: u32) {
    let mut message = rt::Message::new(rt::MSG_FS_DONE);
    message.words[0] = status;
    message.len = 1;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn send_done_value(fs_reply: u32, status: u32, value: u32) {
    let mut message = rt::Message::new(rt::MSG_FS_DONE);
    message.words[0] = status;
    message.words[1] = value;
    message.len = 2;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn send_data(fs_reply: u32, length: usize) {
    let mut message = rt::Message::new(rt::MSG_FS_DATA);
    message.words[0] = length as u32;
    message.len = 1;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn send_fd_reply(fs_reply: u32, fd: Option<u32>) {
    let mut message = rt::Message::new(rt::MSG_FS_FD);
    match fd {
        Some(fd) => {
            message.words[0] = 0;
            message.words[1] = fd;
        }
        None => {
            message.words[0] = 1;
            message.words[1] = 0;
        }
    }
    message.len = 2;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn send_stat(fs_reply: u32, status: u32, mode: u32, size: u32) {
    let mut message = rt::Message::new(rt::MSG_FS_STAT);
    message.words[0] = status;
    message.words[1] = mode;
    message.words[2] = size;
    message.len = 3;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn send_name(fs_reply: u32, name: &[u8]) {
    if name.len() <= MAX_INLINE_NAME {
        let mut message = rt::Message::new(rt::MSG_FS_NAME);
        encode_name(&mut message, name);
        message.len = 1 + ((name.len() as u32 + 3) / 4);
        let _ = rt::endpoint_send_blocking(fs_reply, &message);
        return;
    }
    let mut offset = 0usize;
    while offset < name.len() {
        let mut chunk = name.len() - offset;
        if chunk > MAX_NAME_CHUNK {
            chunk = MAX_NAME_CHUNK;
        }
        let mut message = rt::Message::new(rt::MSG_FS_NAME_PART);
        message.words[0] = name.len() as u32;
        message.words[1] = offset as u32;
        message.words[2] = chunk as u32;
        let mut index = 0usize;
        while index < chunk {
            message.words[3 + index / 4] |= (name[offset + index] as u32) << ((index % 4) * 8);
            index += 1;
        }
        message.len = 3 + ((chunk as u32 + 3) / 4);
        let _ = rt::endpoint_send_blocking(fs_reply, &message);
        offset += chunk;
    }
}

fn copy_data_from_shared(length: usize) -> bool {
    if length > SECTOR {
        return false;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        data_buf()[index] = sh[index];
        index += 1;
    }
    true
}

fn copy_data_to_shared(length: usize) {
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        sh[index] = data_buf()[index];
        index += 1;
    }
}

fn ascii_eq_ignore_case(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    while index < left.len() {
        if lower(left[index]) != lower(right[index]) {
            return false;
        }
        index += 1;
    }
    true
}

/// Look up one path component by scanning its parent directory. This avoids
/// fatfs' cross-type open probes, which can stall on a file in a subdirectory
/// when the no-alloc crate is used.
fn lookup_entry(relative: &str) -> Option<(bool, u32)> {
    if relative.is_empty() {
        return Some((true, 0));
    }
    let bytes = relative.as_bytes();
    let mut split = bytes.len();
    while split > 0 && bytes[split - 1] != b'/' {
        split -= 1;
    }
    let name = &bytes[split..];
    if name.is_empty() {
        return None;
    }
    let parent = if split == 0 {
        ""
    } else {
        core::str::from_utf8(&bytes[..split - 1]).ok()?
    };
    let fs = filesystem()?;
    let root = fs.root_dir();
    let directory = if parent.is_empty() {
        root
    } else {
        root.open_dir(parent).ok()?
    };
    for item in directory.iter() {
        let entry = item.ok()?;
        if entry
            .attributes()
            .contains(fatfs::FileAttributes::VOLUME_ID)
        {
            continue;
        }
        let raw = entry.short_file_name_as_bytes();
        if raw.is_empty() || raw[0] == b'.' {
            continue;
        }
        let long = entry.file_name();
        if ascii_eq_ignore_case(raw, name) || ascii_eq_ignore_case(long.as_bytes(), name) {
            let size = if entry.is_dir() {
                0
            } else {
                entry.len() as u32
            };
            return Some((entry.is_dir(), size));
        }
    }
    None
}

fn stat_path(fs_reply: u32, absolute: &[u8]) -> bool {
    if absolute == b"/dev/block0" {
        send_stat(fs_reply, 0, 0o060444, 0);
        return true;
    }
    if is_ext4() {
        return ext4_stat_path(fs_reply, absolute);
    }
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    match lookup_entry(relative) {
        Some((is_dir, size)) => {
            send_stat(fs_reply, 0, if is_dir { MODE_DIR } else { MODE_FILE }, size);
            true
        }
        None => {
            send_stat(fs_reply, 1, 0, 0);
            false
        }
    }
}

fn open_path(absolute: &[u8], flags: u32) -> Option<u32> {
    if absolute == b"/dev/block0" {
        return open_block_device(flags);
    }
    if is_ext4() {
        return ext4_open_path(absolute, flags);
    }
    let fs = filesystem()?;
    let relative = relative_str(absolute)?;
    if relative.is_empty() {
        return None;
    }
    let root = fs.root_dir();
    let existing = lookup_entry(relative);
    if let Some((true, _)) = existing {
        return None;
    }
    if existing.is_none() && (flags & O_CREAT) == 0 {
        return None;
    }
    if existing.is_some() && (flags & O_CREAT) != 0 && (flags & O_EXCL) != 0 {
        return None;
    }
    if existing.is_some() && (flags & O_TRUNC) != 0 && (flags & O_ACCMODE) == O_RDONLY {
        return None;
    }
    if existing.is_none() {
        if root.create_file(relative).is_err() {
            return None;
        }
    }
    if existing.is_some() && (flags & O_TRUNC) != 0 {
        let mut file = root.open_file(relative).ok()?;
        if file.truncate().is_err() {
            return None;
        }
    }
    let mut path = [0u8; MAX_FD_PATH];
    if relative.len() > MAX_FD_PATH {
        return None;
    }
    let mut index = 0usize;
    while index < relative.len() {
        path[index] = relative.as_bytes()[index];
        index += 1;
    }
    let mut slot = 0usize;
    while slot < MAX_FDS {
        if !unsafe { FDS[slot].used } {
            unsafe {
                FDS[slot] = Fd {
                    path,
                    path_len: relative.len(),
                    offset: 0,
                    flags,
                    used: true,
                    block_device: false,
                };
            }
            return Some(slot as u32);
        }
        slot += 1;
    }
    None
}

fn fd_close(index: u32) -> bool {
    if index as usize >= MAX_FDS || !unsafe { FDS[index as usize].used } {
        return false;
    }
    unsafe {
        FDS[index as usize].used = false;
    }
    true
}

fn fd_read_block(fs_reply: u32, index: u32, offset: u32, maximum: usize) -> bool {
    let sector = offset / SECTOR as u32;
    let within = (offset % SECTOR as u32) as usize;
    let amount = core::cmp::min(maximum, SECTOR - within);
    let mut sector_data = [0u8; SECTOR];
    if !read_sector(sector, &mut sector_data) {
        return false;
    }
    data_buf()[..amount].copy_from_slice(&sector_data[within..within + amount]);
    copy_data_to_shared(amount);
    send_data(fs_reply, amount);
    send_done(fs_reply, 0);
    unsafe {
        FDS[index as usize].offset = offset + amount as u32;
    }
    true
}

fn fd_read(fs_reply: u32, index: u32, maximum: usize) -> bool {
    if index as usize >= MAX_FDS || maximum > SECTOR {
        return false;
    }
    let (path, path_len, offset, flags, block_device) = unsafe {
        let fd = FDS[index as usize];
        if !fd.used {
            return false;
        }
        (fd.path, fd.path_len, fd.offset, fd.flags, fd.block_device)
    };
    if (flags & O_ACCMODE) == O_WRONLY {
        return false;
    }
    if block_device {
        return fd_read_block(fs_reply, index, offset, maximum);
    }
    if is_ext4() {
        let relative = match core::str::from_utf8(&path[..path_len]) {
            Ok(value) => value,
            Err(_) => return false,
        };
        return ext4_fd_read(fs_reply, index, relative, offset, maximum);
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match core::str::from_utf8(&path[..path_len]) {
        Ok(value) => value,
        Err(_) => return false,
    };
    let root = fs.root_dir();
    let mut file = match root.open_file(relative) {
        Ok(file) => file,
        Err(_) => return false,
    };
    if file.seek(SeekFrom::Start(offset as u64)).is_err() {
        return false;
    }
    let amount = match file.read(&mut data_buf()[..maximum]) {
        Ok(amount) => amount,
        Err(_) => return false,
    };
    copy_data_to_shared(amount);
    send_data(fs_reply, amount);
    send_done(fs_reply, 0);
    unsafe {
        FDS[index as usize].offset = offset + amount as u32;
    }
    true
}

fn fd_write(index: u32, length: usize) -> bool {
    if index as usize >= MAX_FDS || length > SECTOR || !copy_data_from_shared(length) {
        return false;
    }
    let (path, path_len, offset, flags, block_device) = unsafe {
        let fd = FDS[index as usize];
        if !fd.used {
            return false;
        }
        (fd.path, fd.path_len, fd.offset, fd.flags, fd.block_device)
    };
    if block_device || (flags & O_ACCMODE) == O_RDONLY {
        return false;
    }
    if is_ext4() {
        let relative = match core::str::from_utf8(&path[..path_len]) {
            Ok(value) => value,
            Err(_) => return false,
        };
        return ext4_fd_write(index, relative, offset, length, flags);
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match core::str::from_utf8(&path[..path_len]) {
        Ok(value) => value,
        Err(_) => return false,
    };
    let root = fs.root_dir();
    let mut file = match root.open_file(relative) {
        Ok(file) => file,
        Err(_) => return false,
    };
    let write_offset = if (flags & O_APPEND) != 0 {
        match file.seek(SeekFrom::End(0)) {
            Ok(position) if position <= u32::MAX as u64 => position as u32,
            _ => return false,
        }
    } else {
        if file.seek(SeekFrom::Start(offset as u64)).is_err() {
            return false;
        }
        offset
    };
    if file.write_all(&data_buf()[..length]).is_err() {
        return false;
    }
    unsafe {
        FDS[index as usize].offset = write_offset + length as u32;
    }
    true
}

fn read_path(fs_reply: u32, absolute: &[u8]) -> bool {
    if is_ext4() {
        return ext4_read_path(fs_reply, absolute);
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    let root = fs.root_dir();
    let mut file = match root.open_file(relative) {
        Ok(file) => file,
        Err(_) => return false,
    };
    let amount = match file.read(&mut data_buf()[..]) {
        Ok(amount) => amount,
        Err(_) => return false,
    };
    copy_data_to_shared(amount);
    send_data(fs_reply, amount);
    true
}

fn save_path(absolute: &[u8], length: usize) -> bool {
    if is_ext4() {
        return ext4_save_path(absolute, length);
    }
    if length > SECTOR || !copy_data_from_shared(length) {
        return false;
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    let root = fs.root_dir();
    if let Some((true, _)) = lookup_entry(relative) {
        return false;
    }
    let mut file = match root.create_file(relative) {
        Ok(file) => file,
        Err(_) => return false,
    };
    if file.truncate().is_err() {
        return false;
    }
    file.write_all(&data_buf()[..length]).is_ok()
}

fn split_parent_name(relative: &str) -> Option<(&str, &str)> {
    let bytes = relative.as_bytes();
    let mut split = bytes.len();
    while split > 0 && bytes[split - 1] != b'/' {
        split -= 1;
    }
    let name = &relative[split..];
    if name.is_empty() {
        return None;
    }
    let parent = if split == 0 {
        ""
    } else {
        &relative[..split - 1]
    };
    Some((parent, name))
}

fn fat_rename_path(old_absolute: &[u8], new_absolute: &[u8]) -> bool {
    let old_relative = match relative_str(old_absolute) {
        Some(value) => value,
        None => return false,
    };
    let new_relative = match relative_str(new_absolute) {
        Some(value) => value,
        None => return false,
    };
    if old_relative.is_empty() || new_relative.is_empty() {
        return false;
    }
    if old_relative == new_relative {
        return lookup_entry(old_relative).is_some();
    }
    let source = match lookup_entry(old_relative) {
        Some(value) => value,
        None => return false,
    };
    let destination = lookup_entry(new_relative);
    if let Some((destination_is_dir, _)) = destination {
        if source.0 != destination_is_dir {
            // A file cannot replace a directory and a directory cannot replace
            // a file.
            return false;
        }
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let (old_parent, old_name) = match split_parent_name(old_relative) {
        Some(value) => value,
        None => return false,
    };
    let (new_parent, new_name) = match split_parent_name(new_relative) {
        Some(value) => value,
        None => return false,
    };
    let first_attempt = {
        let source_dir = if old_parent.is_empty() {
            fs.root_dir()
        } else {
            match fs.root_dir().open_dir(old_parent) {
                Ok(dir) => dir,
                Err(_) => return false,
            }
        };
        let destination_dir = if new_parent.is_empty() {
            fs.root_dir()
        } else {
            match fs.root_dir().open_dir(new_parent) {
                Ok(dir) => dir,
                Err(_) => return false,
            }
        };
        source_dir.rename(old_name, &destination_dir, new_name).is_ok()
    };
    if first_attempt {
        return true;
    }
    if destination.is_none() {
        return false;
    }
    // The first rename failed because the destination exists. Remove the
    // replacement target and retry. This is intentionally not atomic.
    if fs.root_dir().remove(new_relative).is_err() {
        return false;
    }
    let source_dir = if old_parent.is_empty() {
        fs.root_dir()
    } else {
        match fs.root_dir().open_dir(old_parent) {
            Ok(dir) => dir,
            Err(_) => return false,
        }
    };
    let destination_dir = if new_parent.is_empty() {
        fs.root_dir()
    } else {
        match fs.root_dir().open_dir(new_parent) {
            Ok(dir) => dir,
            Err(_) => return false,
        }
    };
    source_dir.rename(old_name, &destination_dir, new_name).is_ok()
}

fn ext4_directory_is_empty(relative: &str) -> bool {
    let fs = match ext4fs() {
        Some(fs) => fs,
        None => return false,
    };
    let inode = match ext4_resolve(relative) {
        Some(value) => value,
        None => return false,
    };
    let entries = match fs.fuse_readdir(inode as u64, 0, 0) {
        Ok(entries) => entries,
        Err(_) => return false,
    };
    for entry in entries {
        let length = entry.name_len as usize;
        if length == 0 {
            continue;
        }
        if length > MAX_NAME {
            return false;
        }
        let name = &entry.name[..length];
        if name != b"." && name != b".." {
            return false;
        }
    }
    true
}

fn ext4_rename_path(old_absolute: &[u8], new_absolute: &[u8]) -> bool {
    let old_relative = match relative_str(old_absolute) {
        Some(value) => value,
        None => return false,
    };
    let new_relative = match relative_str(new_absolute) {
        Some(value) => value,
        None => return false,
    };
    if old_relative.is_empty() || new_relative.is_empty() {
        return false;
    }
    if old_relative == new_relative {
        return ext4_resolve(old_relative).is_some();
    }
    let source_inode = match ext4_resolve(old_relative) {
        Some(value) => value,
        None => return false,
    };
    let source_attr = match ext4_attr(old_relative) {
        Some(value) => value,
        None => return false,
    };
    let is_directory = source_attr.kind == InodeFileType::S_IFDIR;
    if is_directory {
        let old_bytes = old_relative.as_bytes();
        let new_bytes = new_relative.as_bytes();
        if new_bytes.len() > old_bytes.len()
            && &new_bytes[..old_bytes.len()] == old_bytes
            && new_bytes[old_bytes.len()] == b'/'
        {
            return false;
        }
    }
    let destination = ext4_resolve(new_relative);
    if destination.is_some() {
        let destination_attr = match ext4_attr(new_relative) {
            Some(value) => value,
            None => return false,
        };
        let destination_is_directory = destination_attr.kind == InodeFileType::S_IFDIR;
        if is_directory != destination_is_directory {
            // A file cannot replace a directory and a directory cannot replace
            // a file.
            return false;
        }
        if is_directory && !ext4_directory_is_empty(new_relative) {
            return false;
        }
    }
    let (old_parent, old_name) = match ext4_parent_name(old_relative) {
        Some(value) => value,
        None => return false,
    };
    let (new_parent, new_name) = match ext4_parent_name(new_relative) {
        Some(value) => value,
        None => return false,
    };
    let fs = match ext4fs_mut() {
        Some(fs) => fs,
        None => return false,
    };
    match fs.fuse_getattr(new_parent) {
        Ok(attr) if attr.kind == InodeFileType::S_IFDIR => {}
        _ => return false,
    }
    if destination.is_some() {
        // Remove the existing target before installing the new name. This is
        // intentionally not atomic. Directory replacement is allowed only for
        // an empty target (checked above).
        if is_directory {
            if fs.fuse_rmdir(new_parent, new_name).is_err() {
                return false;
            }
            // fuse_rmdir does not maintain the parent link count; the removed
            // directory's `..` entry pointed at the parent.
            let mut parent_ref = fs.get_inode_ref(new_parent as u32);
            let links = parent_ref.inode.links_count();
            if links > 0 {
                parent_ref.inode.set_links_count(links - 1);
            }
            fs.write_back_inode(&mut parent_ref);
        } else if fs.fuse_unlink(new_parent, new_name).is_err() {
            return false;
        }
    }
    let mut child = fs.get_inode_ref(source_inode);
    if old_parent == new_parent {
        let mut parent = fs.get_inode_ref(old_parent as u32);
        if fs.dir_add_entry(&mut parent, &child, new_name).is_err() {
            return false;
        }
        if fs.dir_remove_entry(&mut parent, old_name).is_err() {
            return false;
        }
        fs.write_back_inode(&mut parent);
        return true;
    }
    let mut old_parent_ref = fs.get_inode_ref(old_parent as u32);
    let mut new_parent_ref = fs.get_inode_ref(new_parent as u32);
    if is_directory && old_parent_ref.inode.links_count() <= 1 {
        return false;
    }
    if fs
        .dir_add_entry(&mut new_parent_ref, &child, new_name)
        .is_err()
    {
        return false;
    }
    if fs.dir_remove_entry(&mut old_parent_ref, old_name).is_err() {
        return false;
    }
    if is_directory {
        if fs.dir_remove_entry(&mut child, "..").is_err() {
            return false;
        }
        if fs.dir_add_entry(&mut child, &new_parent_ref, "..").is_err() {
            return false;
        }
        let old_links = old_parent_ref.inode.links_count();
        let new_links = new_parent_ref.inode.links_count();
        old_parent_ref.inode.set_links_count(old_links - 1);
        new_parent_ref.inode.set_links_count(new_links + 1);
        fs.write_back_inode(&mut child);
    }
    fs.write_back_inode(&mut new_parent_ref);
    fs.write_back_inode(&mut old_parent_ref);
    true
}

fn rename_path(old_absolute: &[u8], new_absolute: &[u8]) -> bool {
    if is_ext4() {
        ext4_rename_path(old_absolute, new_absolute)
    } else {
        fat_rename_path(old_absolute, new_absolute)
    }
}

fn mkdir_path(absolute: &[u8]) -> bool {
    if is_ext4() {
        return ext4_mkdir_path(absolute);
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    let root = fs.root_dir();
    if lookup_entry(relative).is_some() {
        return false;
    }
    root.create_dir(relative).is_ok()
}

fn chdir_path(absolute: &[u8]) -> bool {
    if is_ext4() {
        return ext4_chdir_path(absolute);
    }
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    let valid = match lookup_entry(relative) {
        Some((is_dir, _)) => is_dir,
        None => false,
    };
    valid && set_cwd(absolute)
}

fn remove_path(absolute: &[u8]) -> bool {
    if is_ext4() {
        return ext4_remove_path(absolute);
    }
    let fs = match filesystem() {
        Some(fs) => fs,
        None => return false,
    };
    let relative = match relative_str(absolute) {
        Some(value) => value,
        None => return false,
    };
    if relative.is_empty() {
        return false;
    }
    fs.root_dir().remove(relative).is_ok()
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let block_request = rt::BOOTSTRAP_CAP0;
    let block_reply = rt::BOOTSTRAP_CAP1;
    let fs_request = rt::BOOTSTRAP_CAP2;
    let fs_reply = rt::BOOTSTRAP_CAP3;
    unsafe {
        BLOCK_REQUEST = block_request;
        BLOCK_REPLY = block_reply;
    }
    let shared_cap = match rt::shared_create(1) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let shared_va = match rt::shared_map(shared_cap) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    unsafe {
        SHARED_VA = shared_va;
        CWD[0] = b'/';
        CWD_LEN = 1;
    }
    let rights = rt::RIGHTS_MAP
        | rt::RIGHTS_READ
        | rt::RIGHTS_WRITE
        | rt::RIGHTS_TRANSFER
        | rt::RIGHTS_DUPLICATE;
    let block_cap = match rt::cap_dup(shared_cap, rights) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let attach = rt::Message::new(rt::MSG_BLOCK_ATTACH);
    if rt::endpoint_send_cap_blocking(block_request, &attach, block_cap).is_err() {
        fail();
    }
    match rt::endpoint_recv_blocking(block_reply) {
        Ok(reply) if reply.tag == rt::MSG_BLOCK_ATTACHED => {}
        _ => fail(),
    }
    if !mount() {
        fail();
    }
    let shell_cap = match rt::cap_dup(shared_cap, rights) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let attach_shell = rt::Message::new(rt::MSG_FS_ATTACH);
    if rt::endpoint_send_cap_blocking(fs_reply, &attach_shell, shell_cap).is_err() {
        fail();
    }
    send_bytes(MOUNTED);
    send_bytes(READY);
    let mut input_path = [0u8; MAX_PATH + 1];
    let mut absolute = [0u8; MAX_PATH + 1];
    loop {
        let message = match rt::endpoint_recv_blocking(fs_request) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        if message.tag == rt::MSG_FS_GETCWD {
            let cwd = cwd_bytes();
            let mut index = 0usize;
            while index < cwd.len() {
                shared()[index] = cwd[index];
                index += 1;
            }
            send_data(fs_reply, cwd.len());
            send_done(fs_reply, 0);
            continue;
        }
        if message.tag == rt::MSG_FS_RENAME {
            let mut old_input = [0u8; MAX_PATH + 1];
            let mut new_input = [0u8; MAX_PATH + 1];
            let old_length = match copy_path_from_shared_at(
                message.words[0] as usize,
                rt::FS_PATH_OFFSET,
                &mut old_input,
            ) {
                Some(value) => value,
                None => {
                    send_done(fs_reply, 1);
                    continue;
                }
            };
            let new_length = match copy_path_from_shared_at(
                message.words[1] as usize,
                rt::FS_PATH2_OFFSET,
                &mut new_input,
            ) {
                Some(value) => value,
                None => {
                    send_done(fs_reply, 1);
                    continue;
                }
            };
            let base = cwd_bytes();
            let mut old_absolute = [0u8; MAX_PATH + 1];
            let mut new_absolute = [0u8; MAX_PATH + 1];
            let old_absolute_length =
                match absolute_path(base, &old_input[..old_length], &mut old_absolute) {
                    Some(value) => value,
                    None => {
                        send_done(fs_reply, 1);
                        continue;
                    }
                };
            let new_absolute_length =
                match absolute_path(base, &new_input[..new_length], &mut new_absolute) {
                    Some(value) => value,
                    None => {
                        send_done(fs_reply, 1);
                        continue;
                    }
                };
            let ok = rename_path(
                &old_absolute[..old_absolute_length],
                &new_absolute[..new_absolute_length],
            );
            send_done(fs_reply, if ok { 0 } else { 1 });
            continue;
        }
        if message.tag == rt::MSG_FS_STAT_PATH {
            let length = match copy_path_from_shared(&message, &mut input_path) {
                Some(length) => length,
                None => {
                    send_stat(fs_reply, 1, 0, 0);
                    continue;
                }
            };
            let base = cwd_bytes();
            let absolute_len = match absolute_path(base, &input_path[..length], &mut absolute) {
                Some(value) => value,
                None => {
                    send_stat(fs_reply, 1, 0, 0);
                    continue;
                }
            };
            stat_path(fs_reply, &absolute[..absolute_len]);
            continue;
        }
        if message.tag == rt::MSG_FS_OPEN {
            let length = match copy_path_from_shared(&message, &mut input_path) {
                Some(length) => length,
                None => {
                    send_fd_reply(fs_reply, None);
                    continue;
                }
            };
            let base = cwd_bytes();
            let fd = match absolute_path(base, &input_path[..length], &mut absolute) {
                Some(absolute_len) => open_path(&absolute[..absolute_len], message.words[1]),
                None => None,
            };
            send_fd_reply(fs_reply, fd);
            continue;
        }
        if message.tag == rt::MSG_FS_STAT_FD {
            let fd = message.words[0] as usize;
            if fd >= MAX_FDS || !unsafe { FDS[fd].used } {
                send_stat(fs_reply, 1, 0, 0);
                continue;
            }
            let mut absolute = [0u8; MAX_FD_PATH + 1];
            absolute[0] = b'/';
            let length = unsafe { FDS[fd].path_len };
            if length > MAX_FD_PATH {
                send_stat(fs_reply, 1, 0, 0);
                continue;
            }
            let mut index = 0usize;
            while index < length {
                absolute[index + 1] = unsafe { FDS[fd].path[index] };
                index += 1;
            }
            stat_path(fs_reply, &absolute[..length + 1]);
            continue;
        }
        if message.tag == rt::MSG_FS_SEEK {
            let fd = message.words[0] as usize;
            if fd >= MAX_FDS || !unsafe { FDS[fd].used } {
                send_done_value(fs_reply, 1, 0);
                continue;
            }
            let offset = message.words[1] as i32;
            let whence = message.words[2];
            if unsafe { FDS[fd].block_device } {
                let base = match whence {
                    0 => 0i64,
                    1 => unsafe { FDS[fd].offset as i64 },
                    _ => {
                        send_done_value(fs_reply, 1, 0);
                        continue;
                    }
                };
                let target = base + offset as i64;
                if target < 0 || target > u32::MAX as i64 {
                    send_done_value(fs_reply, 1, 0);
                    continue;
                }
                unsafe {
                    FDS[fd].offset = target as u32;
                }
                send_done_value(fs_reply, 0, target as u32);
                continue;
            }
            let length = unsafe { FDS[fd].path_len };
            if length > MAX_FD_PATH {
                send_done_value(fs_reply, 1, 0);
                continue;
            }
            let path_slice = unsafe { &FDS[fd].path[..length] };
            let relative = match core::str::from_utf8(path_slice) {
                Ok(value) => value,
                Err(_) => {
                    send_done_value(fs_reply, 1, 0);
                    continue;
                }
            };
            let size = if is_ext4() {
                match ext4_attr(relative) {
                    Some(attr) if attr.kind == InodeFileType::S_IFDIR => {
                        send_done_value(fs_reply, 1, 0);
                        continue;
                    }
                    Some(attr) => attr.size as u64,
                    None => {
                        send_done_value(fs_reply, 1, 0);
                        continue;
                    }
                }
            } else {
                match lookup_entry(relative) {
                    Some((false, size)) => size as u64,
                    _ => {
                        send_done_value(fs_reply, 1, 0);
                        continue;
                    }
                }
            };
            let base = match whence {
                0 => 0i64,
                1 => (unsafe { FDS[fd].offset }) as i64,
                2 => size as i64,
                _ => {
                    send_done_value(fs_reply, 1, 0);
                    continue;
                }
            };
            let target = base + offset as i64;
            if target < 0 || target > u32::MAX as i64 {
                send_done_value(fs_reply, 1, 0);
                continue;
            }
            unsafe {
                FDS[fd].offset = target as u32;
            }
            send_done_value(fs_reply, 0, target as u32);
            continue;
        }
        if message.tag == rt::MSG_FS_CLOSE {
            let ok = fd_close(message.words[0]);
            send_done(fs_reply, if ok { 0 } else { 1 });
            continue;
        }
        if message.tag == rt::MSG_FS_READ_FD {
            let ok = fd_read(fs_reply, message.words[0], message.words[1] as usize);
            if !ok {
                send_done(fs_reply, 1);
            }
            continue;
        }
        if message.tag == rt::MSG_FS_WRITE_FD {
            let ok = fd_write(message.words[0], message.words[1] as usize);
            send_done(fs_reply, if ok { 0 } else { 1 });
            continue;
        }
        let length = match copy_path_from_shared(&message, &mut input_path) {
            Some(length) => length,
            None => {
                send_done(fs_reply, 1);
                continue;
            }
        };
        let base = cwd_bytes();
        let absolute_len = match absolute_path(base, &input_path[..length], &mut absolute) {
            Some(value) => value,
            None => {
                send_done(fs_reply, 1);
                continue;
            }
        };
        let absolute_path = &absolute[..absolute_len];
        let ok = match message.tag {
            rt::MSG_FS_MKDIR => mkdir_path(absolute_path),
            rt::MSG_FS_LIST_PATH => list_dir(fs_reply, absolute_path),
            rt::MSG_FS_READ_PATH => read_path(fs_reply, absolute_path),
            rt::MSG_FS_SAVE_PATH => save_path(absolute_path, message.words[1] as usize),
            rt::MSG_FS_REMOVE_PATH => remove_path(absolute_path),
            rt::MSG_FS_CHDIR => chdir_path(absolute_path),
            _ => false,
        };
        send_done(fs_reply, if ok { 0 } else { 1 });
    }
}

fn print_u32(mut value: u32) {
    let mut buffer = [0u8; 10];
    let mut index = 10usize;
    if value == 0 {
        let _ = rt::write(b"0");
    }
    while value > 0 {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    let _ = rt::write(&buffer[index..]);
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    let _ = rt::write(b"capax-fs: PANIC line ");
    if let Some(location) = info.location() {
        print_u32(location.line());
    }
    let _ = rt::write(b"\n");
    loop {}
}
