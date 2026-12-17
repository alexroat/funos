//! Native IPC message format for M3 capability endpoints.
//!
//! The inline message is exactly 64 bytes on every target: a 32-bit tag, a
//! 32-bit valid-word count (0..=14), and fourteen 32-bit words. Larger transfers
//! use shared-memory capabilities; pointers are never passed across processes.

pub const MESSAGE_BYTES: usize = 64;
pub const MESSAGE_WORDS: usize = 14;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    /// Service-defined operation or message tag.
    pub tag: u32,
    /// Number of valid words in `words` (0..=MESSAGE_WORDS).
    pub len: u32,
    pub words: [u32; MESSAGE_WORDS],
}

impl Message {
    pub const EMPTY: Message = Message {
        tag: 0,
        len: 0,
        words: [0; MESSAGE_WORDS],
    };

    pub const fn new(tag: u32) -> Message {
        Message {
            tag,
            len: 0,
            words: [0; MESSAGE_WORDS],
        }
    }

    /// Build a message from a bounded word slice. Returns `None` when the
    /// payload would exceed the inline message size.
    pub fn with_words(tag: u32, payload: &[u32]) -> Option<Message> {
        if payload.len() > MESSAGE_WORDS {
            return None;
        }
        let mut message = Message::new(tag);
        message.len = payload.len() as u32;
        let mut index = 0usize;
        while index < payload.len() {
            message.words[index] = payload[index];
            index += 1;
        }
        Some(message)
    }

    /// Read a valid payload word.
    pub fn word(&self, index: usize) -> Option<u32> {
        if index >= MESSAGE_WORDS || index >= self.len as usize {
            None
        } else {
            Some(self.words[index])
        }
    }

    /// Write a payload word, growing `len` if needed.
    pub fn set_word(&mut self, index: usize, value: u32) -> bool {
        if index >= MESSAGE_WORDS {
            return false;
        }
        self.words[index] = value;
        if self.len <= index as u32 {
            self.len = index as u32 + 1;
        }
        true
    }

    /// Decode the little-endian user-memory representation. Rejects a length
    /// beyond the inline word capacity.
    pub fn from_bytes(bytes: &[u8; MESSAGE_BYTES]) -> Option<Message> {
        let tag = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let len = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if len as usize > MESSAGE_WORDS {
            return None;
        }
        let mut words = [0u32; MESSAGE_WORDS];
        let mut index = 0usize;
        while index < MESSAGE_WORDS {
            let base = 8 + index * 4;
            words[index] = u32::from_le_bytes([
                bytes[base],
                bytes[base + 1],
                bytes[base + 2],
                bytes[base + 3],
            ]);
            index += 1;
        }
        Some(Message { tag, len, words })
    }

    /// Encode the fixed 64-byte little-endian user-memory representation.
    pub fn to_bytes(&self) -> [u8; MESSAGE_BYTES] {
        let mut bytes = [0u8; MESSAGE_BYTES];
        bytes[0..4].copy_from_slice(&self.tag.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.len.to_le_bytes());
        let mut index = 0usize;
        while index < MESSAGE_WORDS {
            let base = 8 + index * 4;
            bytes[base..base + 4].copy_from_slice(&self.words[index].to_le_bytes());
            index += 1;
        }
        bytes
    }
}

impl Default for Message {
    fn default() -> Message {
        Message::EMPTY
    }
}

#[cfg(test)]
mod tests {
    use super::{Message, MESSAGE_BYTES, MESSAGE_WORDS};
    use core::mem::{align_of, size_of};

    #[test]
    fn message_is_exactly_64_bytes_and_aligned() {
        assert_eq!(size_of::<Message>(), MESSAGE_BYTES);
        assert_eq!(align_of::<Message>(), 4);
        assert_eq!(MESSAGE_WORDS, 14);
    }

    #[test]
    fn byte_encoding_roundtrips_and_rejects_bad_length() {
        let message = Message::with_words(0x1234, &[1, 2, 3, 4]).unwrap();
        let bytes = message.to_bytes();
        assert_eq!(Message::from_bytes(&bytes), Some(message));
        let mut invalid = bytes;
        invalid[4..8].copy_from_slice(&15u32.to_le_bytes());
        assert_eq!(Message::from_bytes(&invalid), None);
    }

    #[test]
    fn payload_bounds_and_growth() {
        let payload = |n: usize| {
            let mut words = [0u32; 14];
            for (index, word) in words.iter_mut().take(n).enumerate() {
                *word = index as u32 + 1;
            }
            words
        };
        let mut message = Message::with_words(7, &payload(14)[..14]).unwrap();
        assert_eq!(message.tag, 7);
        assert_eq!(message.len, 14);
        assert_eq!(message.word(13), Some(14));
        assert_eq!(message.word(14), None);
        assert!(message.set_word(13, 99));
        assert!(!message.set_word(14, 1));

        let mut short = Message::new(1);
        assert!(short.set_word(3, 0xfeed));
        assert_eq!(short.len, 4);
        assert_eq!(short.word(0), Some(0));
        assert_eq!(short.word(3), Some(0xfeed));
        assert_eq!(Message::with_words(1, &[0u32; 15]), None);
        assert_eq!(Message::EMPTY.len, 0);
    }
}
