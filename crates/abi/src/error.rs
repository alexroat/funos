//! Native error taxonomy for the M3 syscall and capability/IPC ABI.
//!
//! A syscall returns a signed machine word: non-negative values are success
//! results, negative values are `-(Error as isize)`. The old `u64::MAX` marker
//! in the M2 syscall stubs is bring-up legacy until those stubs migrate.

/// Stable native error codes. Unknown/removed codes must be rejected rather
/// than treated as success.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Error {
    InvalidArgument = 1,
    InvalidHandle = 2,
    StaleHandle = 3,
    AccessDenied = 4,
    InvalidAddress = 5,
    OutOfMemory = 6,
    NoSlots = 7,
    WouldBlock = 8,
    Timeout = 9,
    NotSupported = 10,
    NotFound = 11,
    AlreadyExists = 12,
    Busy = 13,
    Overflow = 14,
    Cancelled = 15,
    Io = 16,
    Internal = 17,
}

impl Error {
    pub const fn from_code(code: u32) -> Option<Error> {
        match code {
            1 => Some(Error::InvalidArgument),
            2 => Some(Error::InvalidHandle),
            3 => Some(Error::StaleHandle),
            4 => Some(Error::AccessDenied),
            5 => Some(Error::InvalidAddress),
            6 => Some(Error::OutOfMemory),
            7 => Some(Error::NoSlots),
            8 => Some(Error::WouldBlock),
            9 => Some(Error::Timeout),
            10 => Some(Error::NotSupported),
            11 => Some(Error::NotFound),
            12 => Some(Error::AlreadyExists),
            13 => Some(Error::Busy),
            14 => Some(Error::Overflow),
            15 => Some(Error::Cancelled),
            16 => Some(Error::Io),
            17 => Some(Error::Internal),
            _ => None,
        }
    }

    /// Encode an error as the negative value returned by a syscall.
    pub const fn as_wire(self) -> isize {
        -(self as isize)
    }

    /// Decode a negative syscall result. Non-negative values are successes and
    /// unknown negative codes are rejected.
    pub const fn from_wire(value: isize) -> Option<Error> {
        if value >= 0 {
            None
        } else {
            Error::from_code((-value) as u32)
        }
    }
}

/// Result type used by native syscall and service implementations.
pub type SysResult<T> = core::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_wire_roundtrip() {
        let errors = [
            Error::InvalidArgument,
            Error::InvalidHandle,
            Error::StaleHandle,
            Error::AccessDenied,
            Error::InvalidAddress,
            Error::OutOfMemory,
            Error::NoSlots,
            Error::WouldBlock,
            Error::Timeout,
            Error::NotSupported,
            Error::NotFound,
            Error::AlreadyExists,
            Error::Busy,
            Error::Overflow,
            Error::Cancelled,
            Error::Io,
            Error::Internal,
        ];
        for error in errors {
            assert!(error.as_wire() < 0);
            assert_eq!(Error::from_wire(error.as_wire()), Some(error));
            assert_eq!(Error::from_code(error as u32), Some(error));
        }
        assert_eq!(Error::from_wire(0), None);
        assert_eq!(Error::from_wire(1), None);
        assert_eq!(Error::from_code(0), None);
        assert_eq!(Error::from_code(18), None);
    }
}
