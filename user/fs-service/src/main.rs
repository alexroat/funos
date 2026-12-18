//! M4 POSIX bootstrap filesystem: CAPAXFS v2 (hierarchical, persistent).
//!
//! Sector 0 is the superblock, sectors 1..8 the 64 x 64-byte inode table,
//! sector 9 the block bitmap and sectors 10..2047 data blocks. Inodes carry
//! eight direct block pointers (4 KiB per file/directory), parent links and
//! POSIX-style mode bits. Directory entries are 32 bytes: name[16], inode u16,
//! type u8, length u8. Paths may be absolute or relative to the service cwd.
//!
//! Request/reply messages use a shared page: path bytes at offset 2048 and
//! file data at offset 0. The old flat tags are intentionally retired; the
//! shell speaks the path protocol.

#![no_std]
#![no_main]

use capax_runtime as rt;

static START: &[u8] = b"capax-fs: start\n";
static READY: &[u8] = b"capax-fs: ready\n";
static MOUNTED: &[u8] = b"capax-fs: mounted\n";
static FAILED: &[u8] = b"capax-fs: failed\n";

const MAGIC: [u8; 8] = *b"CAPAXFS2";
const VERSION: u32 = 2;
const SECTOR: usize = 512;
const TOTAL_BLOCKS: usize = 2048;
const INODE_COUNT: usize = 64;
const INODE_SIZE: usize = 64;
const INODE_TABLE_SECTOR: u32 = 1;
const INODE_SECTORS: u32 = 8;
const BITMAP_SECTOR: u32 = 9;
const DATA_START: u32 = 10;
const ROOT_INODE: u16 = 1;
const MAX_FILE_BLOCKS: usize = 8;
const MAX_FILE: usize = 4096;
const DIR_ENTRY: usize = 32;
const MAX_NAME: usize = 16;
const MAX_PATH: usize = 255;
const MODE_FILE: u32 = 0o100644;
const MODE_DIR: u32 = 0o040755;
const MAX_FDS: usize = 32;
const O_RDONLY: u32 = 0;
const O_WRONLY: u32 = 1;
const O_ACCMODE: u32 = 3;
const O_CREAT: u32 = 0x40;
const O_TRUNC: u32 = 0x200;

#[derive(Clone, Copy)]
struct Fd {
    inode: u16,
    offset: u32,
    flags: u32,
    used: bool,
}

static mut SUPERBLOCK: [u8; SECTOR] = [0; SECTOR];
static mut INODES: [u8; INODE_COUNT * INODE_SIZE] = [0; INODE_COUNT * INODE_SIZE];
static mut BITMAP: [u8; SECTOR] = [0; SECTOR];
static mut IO: [u8; SECTOR] = [0; SECTOR];
static mut DATA: [u8; SECTOR] = [0; SECTOR];
static mut CWD_INODE: u16 = ROOT_INODE;
static mut FDS: [Fd; MAX_FDS] = [Fd {
    inode: 0,
    offset: 0,
    flags: 0,
    used: false,
}; MAX_FDS];
static mut SHARED_VA: u64 = 0;

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
}

fn superblock() -> &'static mut [u8; SECTOR] {
    unsafe { &mut *core::ptr::addr_of_mut!(SUPERBLOCK) }
}
fn inodes() -> &'static mut [u8; INODE_COUNT * INODE_SIZE] {
    unsafe { &mut *core::ptr::addr_of_mut!(INODES) }
}
fn bitmap() -> &'static mut [u8; SECTOR] {
    unsafe { &mut *core::ptr::addr_of_mut!(BITMAP) }
}
fn io() -> &'static mut [u8; SECTOR] {
    unsafe { &mut *core::ptr::addr_of_mut!(IO) }
}
fn data_buf() -> &'static mut [u8; SECTOR] {
    unsafe { &mut *core::ptr::addr_of_mut!(DATA) }
}
fn shared() -> &'static mut [u8; 4096] {
    unsafe { &mut *(SHARED_VA as *mut [u8; 4096]) }
}

fn read_u16(data: &[u8], offset: usize) -> u16 {
    (data[offset] as u16) | ((data[offset + 1] as u16) << 8)
}
fn read_u32(data: &[u8], offset: usize) -> u32 {
    (data[offset] as u32)
        | ((data[offset + 1] as u32) << 8)
        | ((data[offset + 2] as u32) << 16)
        | ((data[offset + 3] as u32) << 24)
}
fn write_u16(data: &mut [u8], offset: usize, value: u16) {
    data[offset] = (value & 0xff) as u8;
    data[offset + 1] = ((value >> 8) & 0xff) as u8;
}
fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset] = (value & 0xff) as u8;
    data[offset + 1] = ((value >> 8) & 0xff) as u8;
    data[offset + 2] = ((value >> 16) & 0xff) as u8;
    data[offset + 3] = ((value >> 24) & 0xff) as u8;
}

fn block_io(block_request: u32, block_reply: u32, tag: u32, sector: u32) -> bool {
    let mut message = rt::Message::new(tag);
    message.words[0] = sector;
    message.len = 1;
    if rt::endpoint_send_blocking(block_request, &message).is_err() {
        return false;
    }
    match rt::endpoint_recv_blocking(block_reply) {
        Ok(reply) => reply.tag == rt::MSG_BLOCK_DONE && reply.words[0] == 0,
        Err(_) => false,
    }
}

fn block_read(block_request: u32, block_reply: u32, sector: u32, out: &mut [u8; SECTOR]) -> bool {
    if !block_io(block_request, block_reply, rt::MSG_BLOCK_READ, sector) {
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

fn block_write(block_request: u32, block_reply: u32, sector: u32, input: &[u8; SECTOR]) -> bool {
    let sh = shared();
    let mut index = 0usize;
    while index < SECTOR {
        sh[index] = input[index];
        index += 1;
    }
    block_io(block_request, block_reply, rt::MSG_BLOCK_WRITE, sector)
}

fn bit_test(block: usize) -> bool {
    (bitmap()[block / 8] & (1 << (block % 8))) != 0
}
fn bit_set(block: usize) {
    bitmap()[block / 8] |= 1 << (block % 8);
}
fn bit_clear(block: usize) {
    bitmap()[block / 8] &= !(1 << (block % 8));
}

fn inode_base(inode: u16) -> usize {
    inode as usize * INODE_SIZE
}
fn inode_mode(inode: u16) -> u32 {
    if inode == 0 || inode as usize >= INODE_COUNT {
        return 0;
    }
    read_u32(inodes(), inode_base(inode))
}
fn inode_set_mode(inode: u16, mode: u32) {
    write_u32(inodes(), inode_base(inode), mode);
}
fn inode_size(inode: u16) -> u32 {
    read_u32(inodes(), inode_base(inode) + 4)
}
fn inode_set_size(inode: u16, size: u32) {
    write_u32(inodes(), inode_base(inode) + 4, size);
}
fn inode_parent(inode: u16) -> u16 {
    read_u16(inodes(), inode_base(inode) + 8)
}
fn inode_set_parent(inode: u16, parent: u16) {
    write_u16(inodes(), inode_base(inode) + 8, parent);
}
fn inode_direct(inode: u16, index: usize) -> u16 {
    read_u16(inodes(), inode_base(inode) + 12 + index * 2)
}
fn inode_set_direct(inode: u16, index: usize, block: u16) {
    write_u16(inodes(), inode_base(inode) + 12 + index * 2, block);
}
fn is_dir(inode: u16) -> bool {
    (inode_mode(inode) & 0o170000) == 0o040000
}
fn is_file(inode: u16) -> bool {
    (inode_mode(inode) & 0o170000) == 0o100000
}

fn write_bitmap(block_request: u32, block_reply: u32) -> bool {
    block_write(block_request, block_reply, BITMAP_SECTOR, bitmap())
}
fn write_inodes(block_request: u32, block_reply: u32) -> bool {
    let inode_table = inodes();
    let mut sector = 0u32;
    while sector < INODE_SECTORS {
        let mut index = 0usize;
        while index < SECTOR {
            io()[index] = inode_table[(sector as usize) * SECTOR + index];
            index += 1;
        }
        if !block_write(
            block_request,
            block_reply,
            INODE_TABLE_SECTOR + sector,
            io(),
        ) {
            return false;
        }
        sector += 1;
    }
    true
}
fn read_inodes(block_request: u32, block_reply: u32) -> bool {
    let inode_table = inodes();
    let mut sector = 0u32;
    while sector < INODE_SECTORS {
        if !block_read(
            block_request,
            block_reply,
            INODE_TABLE_SECTOR + sector,
            io(),
        ) {
            return false;
        }
        let mut index = 0usize;
        while index < SECTOR {
            inode_table[(sector as usize) * SECTOR + index] = io()[index];
            index += 1;
        }
        sector += 1;
    }
    true
}
fn read_bitmap(block_request: u32, block_reply: u32) -> bool {
    block_read(block_request, block_reply, BITMAP_SECTOR, bitmap())
}

fn format_disk(block_request: u32, block_reply: u32) -> bool {
    let sb = superblock();
    let mut index = 0usize;
    while index < SECTOR {
        sb[index] = 0;
        index += 1;
    }
    index = 0usize;
    while index < MAGIC.len() {
        sb[index] = MAGIC[index];
        index += 1;
    }
    write_u32(sb, 8, VERSION);
    write_u32(sb, 12, SECTOR as u32);
    write_u32(sb, 16, TOTAL_BLOCKS as u32);
    write_u32(sb, 20, INODE_COUNT as u32);
    write_u32(sb, 24, ROOT_INODE as u32);
    write_u32(sb, 28, INODE_TABLE_SECTOR);
    write_u32(sb, 32, INODE_SECTORS);
    write_u32(sb, 36, BITMAP_SECTOR);
    write_u32(sb, 40, DATA_START);
    let inode_table = inodes();
    index = 0usize;
    while index < INODE_COUNT * INODE_SIZE {
        inode_table[index] = 0;
        index += 1;
    }
    let bits = bitmap();
    index = 0usize;
    while index < SECTOR {
        bits[index] = 0;
        index += 1;
    }
    index = 0usize;
    while index < DATA_START as usize {
        bit_set(index);
        index += 1;
    }
    inode_set_mode(ROOT_INODE, MODE_DIR);
    inode_set_parent(ROOT_INODE, ROOT_INODE);
    inode_set_size(ROOT_INODE, 0);
    if !block_write(block_request, block_reply, 0, sb) {
        return false;
    }
    write_inodes(block_request, block_reply) && write_bitmap(block_request, block_reply)
}

fn mount(block_request: u32, block_reply: u32) -> bool {
    if !block_read(block_request, block_reply, 0, superblock()) {
        return false;
    }
    let sb = superblock();
    let mut valid = true;
    let mut index = 0usize;
    while index < MAGIC.len() {
        if sb[index] != MAGIC[index] {
            valid = false;
        }
        index += 1;
    }
    if read_u32(sb, 8) != VERSION {
        valid = false;
    }
    if !valid {
        return format_disk(block_request, block_reply);
    }
    if !read_inodes(block_request, block_reply) || !read_bitmap(block_request, block_reply) {
        return false;
    }
    let root = inode_mode(ROOT_INODE);
    if (root & 0o170000) != 0o040000 {
        return format_disk(block_request, block_reply);
    }
    true
}

fn alloc_block(block_request: u32, block_reply: u32) -> Option<u16> {
    let mut block = DATA_START as usize;
    while block < TOTAL_BLOCKS {
        if !bit_test(block) {
            bit_set(block);
            if !write_bitmap(block_request, block_reply) {
                return None;
            }
            let zero = [0u8; SECTOR];
            if !block_write(block_request, block_reply, block as u32, &zero) {
                return None;
            }
            return Some(block as u16);
        }
        block += 1;
    }
    None
}

fn free_block(block_request: u32, block_reply: u32, block: u16) -> bool {
    if block as usize >= DATA_START as usize && (block as usize) < TOTAL_BLOCKS {
        bit_clear(block as usize);
        return write_bitmap(block_request, block_reply);
    }
    true
}

fn alloc_inode(block_request: u32, block_reply: u32) -> Option<u16> {
    let mut inode = 2u16;
    while (inode as usize) < INODE_COUNT {
        if inode_mode(inode) == 0 {
            let table = inodes();
            let base = inode_base(inode);
            let mut index = 0usize;
            while index < INODE_SIZE {
                table[base + index] = 0;
                index += 1;
            }
            if write_inodes(block_request, block_reply) {
                return Some(inode);
            }
            return None;
        }
        inode += 1;
    }
    None
}

fn truncate_inode(block_request: u32, block_reply: u32, inode: u16) -> bool {
    let mut index = 0usize;
    while index < MAX_FILE_BLOCKS {
        let block = inode_direct(inode, index);
        if block != 0 {
            if !free_block(block_request, block_reply, block) {
                return false;
            }
            inode_set_direct(inode, index, 0);
        }
        index += 1;
    }
    inode_set_size(inode, 0);
    write_inodes(block_request, block_reply)
}

fn free_inode(block_request: u32, block_reply: u32, inode: u16) -> bool {
    if !truncate_inode(block_request, block_reply, inode) {
        return false;
    }
    inode_set_mode(inode, 0);
    write_inodes(block_request, block_reply)
}

fn inode_read(
    block_request: u32,
    block_reply: u32,
    inode: u16,
    offset: usize,
    out: &mut [u8],
) -> bool {
    let size = inode_size(inode) as usize;
    if offset >= size || out.is_empty() {
        return true;
    }
    let total = if offset + out.len() > size {
        size - offset
    } else {
        out.len()
    };
    let mut copied = 0usize;
    while copied < total {
        let position = offset + copied;
        let block_index = position / SECTOR;
        if block_index >= MAX_FILE_BLOCKS {
            return false;
        }
        let block = inode_direct(inode, block_index);
        let in_block = position % SECTOR;
        let mut count = SECTOR - in_block;
        if count > total - copied {
            count = total - copied;
        }
        if block == 0 {
            let mut index = 0usize;
            while index < count {
                out[copied + index] = 0;
                index += 1;
            }
        } else {
            if !block_read(block_request, block_reply, block as u32, io()) {
                return false;
            }
            let mut index = 0usize;
            while index < count {
                out[copied + index] = io()[in_block + index];
                index += 1;
            }
        }
        copied += count;
    }
    true
}

fn inode_write(
    block_request: u32,
    block_reply: u32,
    inode: u16,
    offset: usize,
    input: &[u8],
) -> bool {
    if input.is_empty() {
        return true;
    }
    if offset + input.len() > MAX_FILE {
        return false;
    }
    let mut copied = 0usize;
    while copied < input.len() {
        let position = offset + copied;
        let block_index = position / SECTOR;
        if block_index >= MAX_FILE_BLOCKS {
            return false;
        }
        let mut block = inode_direct(inode, block_index);
        if block == 0 {
            block = match alloc_block(block_request, block_reply) {
                Some(block) => block,
                None => return false,
            };
            inode_set_direct(inode, block_index, block);
        }
        if !block_read(block_request, block_reply, block as u32, io()) {
            return false;
        }
        let in_block = position % SECTOR;
        let mut count = SECTOR - in_block;
        if count > input.len() - copied {
            count = input.len() - copied;
        }
        let mut index = 0usize;
        while index < count {
            io()[in_block + index] = input[copied + index];
            index += 1;
        }
        if !block_write(block_request, block_reply, block as u32, io()) {
            return false;
        }
        copied += count;
    }
    let end = offset + input.len();
    if end > inode_size(inode) as usize {
        inode_set_size(inode, end as u32);
    }
    write_inodes(block_request, block_reply)
}

fn dir_lookup(block_request: u32, block_reply: u32, dir: u16, name: &[u8]) -> Option<(u16, u8)> {
    if !is_dir(dir) || name.is_empty() || name.len() > MAX_NAME {
        return None;
    }
    let entries = (inode_size(dir) as usize) / DIR_ENTRY;
    let mut index = 0usize;
    let mut entry = [0u8; DIR_ENTRY];
    while index < entries {
        if !inode_read(
            block_request,
            block_reply,
            dir,
            index * DIR_ENTRY,
            &mut entry,
        ) {
            return None;
        }
        let length = entry[19] as usize;
        if length == name.len() && length <= MAX_NAME {
            let mut same = true;
            let mut byte = 0usize;
            while byte < length {
                if entry[byte] != name[byte] {
                    same = false;
                }
                byte += 1;
            }
            if same {
                return Some((read_u16(&entry, 16), entry[18]));
            }
        }
        index += 1;
    }
    None
}

fn dir_add(
    block_request: u32,
    block_reply: u32,
    dir: u16,
    name: &[u8],
    child: u16,
    kind: u8,
) -> bool {
    if !is_dir(dir) || name.is_empty() || name.len() > MAX_NAME {
        return false;
    }
    if name == b"." || name == b".." {
        return false;
    }
    let mut entries = (inode_size(dir) as usize) / DIR_ENTRY;
    let mut index = 0usize;
    let mut entry = [0u8; DIR_ENTRY];
    while index < entries {
        if !inode_read(
            block_request,
            block_reply,
            dir,
            index * DIR_ENTRY,
            &mut entry,
        ) {
            return false;
        }
        if read_u16(&entry, 16) == 0 {
            break;
        }
        index += 1;
    }
    if index == entries {
        let offset = entries * DIR_ENTRY;
        if offset + DIR_ENTRY > MAX_FILE {
            return false;
        }
        entries += 1;
        let mut empty = [0u8; DIR_ENTRY];
        if !inode_write(block_request, block_reply, dir, offset, &empty) {
            return false;
        }
        index = entries - 1;
        let _ = &mut empty;
    }
    let mut new_entry = [0u8; DIR_ENTRY];
    let mut byte = 0usize;
    while byte < name.len() {
        new_entry[byte] = name[byte];
        byte += 1;
    }
    new_entry[19] = name.len() as u8;
    write_u16(&mut new_entry, 16, child);
    new_entry[18] = kind;
    inode_write(
        block_request,
        block_reply,
        dir,
        index * DIR_ENTRY,
        &new_entry,
    )
}

fn dir_find_name(
    block_request: u32,
    block_reply: u32,
    dir: u16,
    child: u16,
    out: &mut [u8; MAX_NAME],
) -> Option<usize> {
    let entries = (inode_size(dir) as usize) / DIR_ENTRY;
    let mut index = 0usize;
    let mut entry = [0u8; DIR_ENTRY];
    while index < entries {
        if !inode_read(
            block_request,
            block_reply,
            dir,
            index * DIR_ENTRY,
            &mut entry,
        ) {
            return None;
        }
        if read_u16(&entry, 16) == child && child != 0 {
            let length = entry[19] as usize;
            if length > 0 && length <= MAX_NAME {
                let mut byte = 0usize;
                while byte < length {
                    out[byte] = entry[byte];
                    byte += 1;
                }
                return Some(length);
            }
        }
        index += 1;
    }
    None
}

fn dir_remove(block_request: u32, block_reply: u32, dir: u16, name: &[u8]) -> bool {
    let entries = (inode_size(dir) as usize) / DIR_ENTRY;
    let mut index = 0usize;
    let mut entry = [0u8; DIR_ENTRY];
    while index < entries {
        if !inode_read(
            block_request,
            block_reply,
            dir,
            index * DIR_ENTRY,
            &mut entry,
        ) {
            return false;
        }
        let length = entry[19] as usize;
        if length == name.len() && length <= MAX_NAME {
            let mut same = true;
            let mut byte = 0usize;
            while byte < length {
                if entry[byte] != name[byte] {
                    same = false;
                }
                byte += 1;
            }
            if same {
                let zero = [0u8; DIR_ENTRY];
                return inode_write(block_request, block_reply, dir, index * DIR_ENTRY, &zero);
            }
        }
        index += 1;
    }
    false
}

fn dir_empty(block_request: u32, block_reply: u32, dir: u16) -> bool {
    let entries = (inode_size(dir) as usize) / DIR_ENTRY;
    let mut index = 0usize;
    let mut entry = [0u8; DIR_ENTRY];
    while index < entries {
        if !inode_read(
            block_request,
            block_reply,
            dir,
            index * DIR_ENTRY,
            &mut entry,
        ) {
            return false;
        }
        if read_u16(&entry, 16) != 0 {
            return false;
        }
        index += 1;
    }
    true
}

fn resolve_path(block_request: u32, block_reply: u32, path: &[u8]) -> Option<u16> {
    let mut current = if !path.is_empty() && path[0] == b'/' {
        ROOT_INODE
    } else {
        unsafe { CWD_INODE }
    };
    let mut index = 0usize;
    if !path.is_empty() && path[0] == b'/' {
        index = 1;
    }
    while index < path.len() {
        while index < path.len() && path[index] == b'/' {
            index += 1;
        }
        if index >= path.len() {
            break;
        }
        let start = index;
        while index < path.len() && path[index] != b'/' {
            index += 1;
        }
        let component = &path[start..index];
        if component == b"." {
            continue;
        }
        if component == b".." {
            let parent = inode_parent(current);
            current = if parent == 0 { ROOT_INODE } else { parent };
            continue;
        }
        if component.len() > MAX_NAME || !is_dir(current) {
            return None;
        }
        current = match dir_lookup(block_request, block_reply, current, component) {
            Some((inode, _kind)) => inode,
            None => return None,
        };
    }
    Some(current)
}

fn resolve_parent(block_request: u32, block_reply: u32, path: &[u8]) -> Option<(u16, &[u8])> {
    if path.is_empty() || path == b"/" {
        return None;
    }
    let mut end = path.len();
    while end > 0 && path[end - 1] == b'/' {
        end -= 1;
    }
    if end == 0 {
        return None;
    }
    let path = &path[..end];
    let mut slash = path.len();
    while slash > 0 && path[slash - 1] != b'/' {
        slash -= 1;
    }
    let name = &path[slash..];
    if name.is_empty() || name.len() > MAX_NAME || name == b"." || name == b".." {
        return None;
    }
    let parent = if slash == 0 {
        unsafe { CWD_INODE }
    } else {
        resolve_path(block_request, block_reply, &path[..slash])?
    };
    if !is_dir(parent) {
        return None;
    }
    Some((parent, name))
}

fn cwd_path(block_request: u32, block_reply: u32, out: &mut [u8; 256]) -> Option<usize> {
    let mut names = [[0u8; MAX_NAME]; 16];
    let mut lengths = [0usize; 16];
    let mut depth = 0usize;
    let mut current = unsafe { CWD_INODE };
    while current != ROOT_INODE {
        if depth >= names.len() {
            return None;
        }
        let parent = inode_parent(current);
        if parent == 0 || parent == current {
            return None;
        }
        let mut name = [0u8; MAX_NAME];
        let length = dir_find_name(block_request, block_reply, parent, current, &mut name)?;
        names[depth] = name;
        lengths[depth] = length;
        depth += 1;
        current = parent;
    }
    let mut length = 0usize;
    out[length] = b'/';
    length += 1;
    let mut index = depth;
    while index > 0 {
        index -= 1;
        if length + lengths[index] + 1 > 255 {
            return None;
        }
        if length > 1 {
            out[length] = b'/';
            length += 1;
        }
        let mut byte = 0usize;
        while byte < lengths[index] {
            out[length] = names[index][byte];
            length += 1;
            byte += 1;
        }
    }
    Some(length)
}

fn copy_path_from_shared(message: &rt::Message, out: &mut [u8; MAX_PATH + 1]) -> Option<usize> {
    let length = message.words[0] as usize;
    if length == 0 || length > MAX_PATH {
        return None;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        out[index] = sh[rt::FS_PATH_OFFSET + index];
        index += 1;
    }
    Some(length)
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

fn encode_name(message: &mut rt::Message, name: &[u8]) {
    message.words[0] = name.len() as u32;
    let mut index = 0usize;
    while index < name.len() && index < MAX_NAME {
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
    let mut message = rt::Message::new(rt::MSG_FS_NAME);
    encode_name(&mut message, name);
    message.len = 1 + ((name.len() as u32 + 3) / 4);
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn list_dir(fs_reply: u32, block_request: u32, block_reply: u32, dir: u16) -> bool {
    if !is_dir(dir) {
        return false;
    }
    let entries = (inode_size(dir) as usize) / DIR_ENTRY;
    let mut index = 0usize;
    let mut entry = [0u8; DIR_ENTRY];
    while index < entries {
        if !inode_read(
            block_request,
            block_reply,
            dir,
            index * DIR_ENTRY,
            &mut entry,
        ) {
            return false;
        }
        let inode = read_u16(&entry, 16);
        let length = entry[19] as usize;
        if inode != 0 && length > 0 && length <= MAX_NAME {
            send_name(fs_reply, &entry[..length]);
        }
        index += 1;
    }
    true
}

fn open_path(block_request: u32, block_reply: u32, path: &[u8], flags: u32) -> Option<u32> {
    let (parent, name) = resolve_parent(block_request, block_reply, path)?;
    let inode = match dir_lookup(block_request, block_reply, parent, name) {
        Some((inode, kind)) => {
            if kind != 1 {
                return None;
            }
            inode
        }
        None => {
            if (flags & O_CREAT) == 0 {
                return None;
            }
            let inode = alloc_inode(block_request, block_reply)?;
            inode_set_mode(inode, MODE_FILE);
            inode_set_parent(inode, parent);
            if !write_inodes(block_request, block_reply) {
                let _ = free_inode(block_request, block_reply, inode);
                return None;
            }
            if !dir_add(block_request, block_reply, parent, name, inode, 1) {
                let _ = free_inode(block_request, block_reply, inode);
                return None;
            }
            inode
        }
    };
    if (flags & O_TRUNC) != 0 {
        if (flags & O_ACCMODE) == O_RDONLY {
            return None;
        }
        if !truncate_inode(block_request, block_reply, inode) {
            return None;
        }
    }
    let mut index = 0usize;
    while index < MAX_FDS {
        if !unsafe { FDS[index].used } {
            unsafe {
                FDS[index] = Fd {
                    inode,
                    offset: 0,
                    flags,
                    used: true,
                };
            }
            return Some(index as u32);
        }
        index += 1;
    }
    None
}

fn fd_close(fd_index: u32) -> bool {
    if fd_index as usize >= MAX_FDS {
        return false;
    }
    unsafe {
        if !FDS[fd_index as usize].used {
            return false;
        }
        FDS[fd_index as usize].used = false;
    }
    true
}

fn fd_read(
    block_request: u32,
    block_reply: u32,
    fs_reply: u32,
    fd_index: u32,
    maximum: usize,
) -> bool {
    if fd_index as usize >= MAX_FDS || maximum > SECTOR {
        return false;
    }
    let (inode, offset, flags) = unsafe {
        let fd = FDS[fd_index as usize];
        if !fd.used {
            return false;
        }
        (fd.inode, fd.offset, fd.flags)
    };
    if (flags & O_ACCMODE) == O_WRONLY || !is_file(inode) {
        return false;
    }
    let size = inode_size(inode);
    if offset >= size {
        send_data(fs_reply, 0);
        send_done(fs_reply, 0);
        return true;
    }
    let available = (size - offset) as usize;
    let amount = if available > maximum {
        maximum
    } else {
        available
    };
    if !inode_read(
        block_request,
        block_reply,
        inode,
        offset as usize,
        &mut data_buf()[..amount],
    ) {
        return false;
    }
    copy_data_to_shared(amount);
    send_data(fs_reply, amount);
    send_done(fs_reply, 0);
    unsafe {
        FDS[fd_index as usize].offset = offset + amount as u32;
    }
    true
}

fn fd_write(block_request: u32, block_reply: u32, fd_index: u32, length: usize) -> bool {
    if fd_index as usize >= MAX_FDS || length > SECTOR || !copy_data_from_shared(length) {
        return false;
    }
    let (inode, offset, flags) = unsafe {
        let fd = FDS[fd_index as usize];
        if !fd.used {
            return false;
        }
        (fd.inode, fd.offset, fd.flags)
    };
    if (flags & O_ACCMODE) == O_RDONLY || !is_file(inode) {
        return false;
    }
    if !inode_write(
        block_request,
        block_reply,
        inode,
        offset as usize,
        &data_buf()[..length],
    ) {
        return false;
    }
    unsafe {
        FDS[fd_index as usize].offset = offset + length as u32;
    }
    true
}

fn mkdir_path(block_request: u32, block_reply: u32, path: &[u8]) -> bool {
    let (parent, name) = match resolve_parent(block_request, block_reply, path) {
        Some(value) => value,
        None => return false,
    };
    if dir_lookup(block_request, block_reply, parent, name).is_some() {
        return false;
    }
    let inode = match alloc_inode(block_request, block_reply) {
        Some(inode) => inode,
        None => return false,
    };
    inode_set_mode(inode, MODE_DIR);
    inode_set_parent(inode, parent);
    inode_set_size(inode, 0);
    if !write_inodes(block_request, block_reply) {
        let _ = free_inode(block_request, block_reply, inode);
        return false;
    }
    if !dir_add(block_request, block_reply, parent, name, inode, 2) {
        let _ = free_inode(block_request, block_reply, inode);
        return false;
    }
    true
}

fn save_path(block_request: u32, block_reply: u32, path: &[u8], length: usize) -> bool {
    if length > SECTOR || !copy_data_from_shared(length) {
        return false;
    }
    let (parent, name) = match resolve_parent(block_request, block_reply, path) {
        Some(value) => value,
        None => return false,
    };
    let existing = dir_lookup(block_request, block_reply, parent, name);
    let inode = match existing {
        Some((inode, kind)) => {
            if kind != 1 {
                return false;
            }
            inode
        }
        None => {
            let inode = match alloc_inode(block_request, block_reply) {
                Some(inode) => inode,
                None => return false,
            };
            inode_set_mode(inode, MODE_FILE);
            inode_set_parent(inode, parent);
            if !write_inodes(block_request, block_reply) {
                let _ = free_inode(block_request, block_reply, inode);
                return false;
            }
            if !dir_add(block_request, block_reply, parent, name, inode, 1) {
                let _ = free_inode(block_request, block_reply, inode);
                return false;
            }
            inode
        }
    };
    if !truncate_inode(block_request, block_reply, inode) {
        return false;
    }
    inode_write(block_request, block_reply, inode, 0, &data_buf()[..length])
}

fn remove_path(block_request: u32, block_reply: u32, path: &[u8]) -> bool {
    let (parent, name) = match resolve_parent(block_request, block_reply, path) {
        Some(value) => value,
        None => return false,
    };
    let (inode, kind) = match dir_lookup(block_request, block_reply, parent, name) {
        Some(value) => value,
        None => return false,
    };
    if inode == ROOT_INODE {
        return false;
    }
    if kind == 2 && !dir_empty(block_request, block_reply, inode) {
        return false;
    }
    if !dir_remove(block_request, block_reply, parent, name) {
        return false;
    }
    free_inode(block_request, block_reply, inode)
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let block_request = rt::BOOTSTRAP_CAP0;
    let block_reply = rt::BOOTSTRAP_CAP1;
    let fs_request = rt::BOOTSTRAP_CAP2;
    let fs_reply = rt::BOOTSTRAP_CAP3;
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
    if !mount(block_request, block_reply) {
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
    let mut path = [0u8; MAX_PATH + 1];
    loop {
        let message = match rt::endpoint_recv_blocking(fs_request) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        if message.tag == rt::MSG_FS_GETCWD {
            let mut cwd = [0u8; 256];
            match cwd_path(block_request, block_reply, &mut cwd) {
                Some(length) => {
                    let mut index = 0usize;
                    while index < length {
                        shared()[index] = cwd[index];
                        index += 1;
                    }
                    send_data(fs_reply, length);
                    send_done(fs_reply, 0);
                }
                None => send_done(fs_reply, 1),
            }
            continue;
        }
        if message.tag == rt::MSG_FS_STAT_PATH {
            let length = match copy_path_from_shared(&message, &mut path) {
                Some(length) => length,
                None => {
                    send_stat(fs_reply, 1, 0, 0);
                    continue;
                }
            };
            match resolve_path(block_request, block_reply, &path[..length]) {
                Some(inode) => send_stat(fs_reply, 0, inode_mode(inode), inode_size(inode)),
                None => send_stat(fs_reply, 1, 0, 0),
            }
            continue;
        }
        if message.tag == rt::MSG_FS_OPEN {
            let length = match copy_path_from_shared(&message, &mut path) {
                Some(length) => length,
                None => {
                    send_fd_reply(fs_reply, None);
                    continue;
                }
            };
            let fd = open_path(
                block_request,
                block_reply,
                &path[..length],
                message.words[1],
            );
            send_fd_reply(fs_reply, fd);
            continue;
        }
        if message.tag == rt::MSG_FS_CLOSE {
            let _ = fd_close(message.words[0]);
            send_done(fs_reply, 0);
            continue;
        }
        if message.tag == rt::MSG_FS_READ_FD {
            let ok = fd_read(
                block_request,
                block_reply,
                fs_reply,
                message.words[0],
                message.words[1] as usize,
            );
            if !ok {
                send_done(fs_reply, 1);
            }
            continue;
        }
        if message.tag == rt::MSG_FS_WRITE_FD {
            let ok = fd_write(
                block_request,
                block_reply,
                message.words[0],
                message.words[1] as usize,
            );
            send_done(fs_reply, if ok { 0 } else { 1 });
            continue;
        }

        let length = match copy_path_from_shared(&message, &mut path) {
            Some(length) => length,
            None => {
                send_done(fs_reply, 1);
                continue;
            }
        };
        let path = &path[..length];
        let ok = match message.tag {
            rt::MSG_FS_MKDIR => mkdir_path(block_request, block_reply, path),
            rt::MSG_FS_LIST_PATH => match resolve_path(block_request, block_reply, path) {
                Some(dir) => list_dir(fs_reply, block_request, block_reply, dir),
                None => false,
            },
            rt::MSG_FS_READ_PATH => match resolve_path(block_request, block_reply, path) {
                Some(inode) if is_file(inode) => {
                    let size = inode_size(inode) as usize;
                    let amount = if size > SECTOR { SECTOR } else { size };
                    let ok = inode_read(
                        block_request,
                        block_reply,
                        inode,
                        0,
                        &mut data_buf()[..amount],
                    );
                    if ok {
                        copy_data_to_shared(amount);
                        send_data(fs_reply, amount);
                    }
                    ok
                }
                _ => false,
            },
            rt::MSG_FS_SAVE_PATH => {
                save_path(block_request, block_reply, path, message.words[1] as usize)
            }
            rt::MSG_FS_REMOVE_PATH => remove_path(block_request, block_reply, path),
            rt::MSG_FS_CHDIR => match resolve_path(block_request, block_reply, path) {
                Some(dir) if is_dir(dir) => {
                    unsafe {
                        CWD_INODE = dir;
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if message.tag == rt::MSG_FS_LIST_PATH && ok {
            send_done(fs_reply, 0);
        } else {
            send_done(fs_reply, if ok { 0 } else { 1 });
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
