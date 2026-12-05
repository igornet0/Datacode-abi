//! Error codes on the VM ↔ module boundary. The VM maps them to `try/catch`.
//!
//! `DatacodeError` is a `#[repr(C)]` enum. New variants are only ever appended
//! (never renumbered), which keeps the numeric contract stable. The enum is
//! **exhaustive** on purpose: a runtime that receives an unknown discriminant
//! from a C module has already triggered undefined behaviour when it read the
//! value as this type. C authors must only emit the values listed here.

use core::fmt;

/// Error codes passed from a module to the VM.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DatacodeError {
    /// No error.
    Ok = 0,
    /// Wrong argument/operand type (`TypeError:` in DataCode).
    TypeError = 1,
    /// Generic runtime failure (`RuntimeError:`).
    RuntimeError = 2,
    /// A panic was caught at the FFI boundary. The VM reports it as a runtime
    /// error; the process keeps running.
    Panic = 3,
    /// Invalid argument value (`ValueError:`). ABI **1.15+**.
    ValueError = 4,
    /// I/O or browser/network failure (`IOError:`). ABI **1.15+**.
    IOError = 5,
    /// Missing key / attribute (`KeyError:`). ABI **1.15+**.
    KeyError = 6,
    /// Denied by the host policy (`PermissionError:`). ABI **1.15+**.
    PermissionError = 7,
}

impl DatacodeError {
    /// Stable wire value of the variant.
    #[must_use]
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Short symbolic name, useful in diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "Ok",
            Self::TypeError => "TypeError",
            Self::RuntimeError => "RuntimeError",
            Self::Panic => "Panic",
            Self::ValueError => "ValueError",
            Self::IOError => "IOError",
            Self::KeyError => "KeyError",
            Self::PermissionError => "PermissionError",
        }
    }

    /// `true` for [`DatacodeError::Ok`].
    #[must_use]
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }
}

impl fmt::Display for DatacodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Conversion from the stable wire value. Returns `None` for unknown codes so
/// callers never construct an invalid `#[repr(C)]` enum.
impl TryFrom<i32> for DatacodeError {
    type Error = i32;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Ok),
            1 => Ok(Self::TypeError),
            2 => Ok(Self::RuntimeError),
            3 => Ok(Self::Panic),
            4 => Ok(Self::ValueError),
            5 => Ok(Self::IOError),
            6 => Ok(Self::KeyError),
            7 => Ok(Self::PermissionError),
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_values_are_stable() {
        assert_eq!(DatacodeError::Ok.as_i32(), 0);
        assert_eq!(DatacodeError::TypeError.as_i32(), 1);
        assert_eq!(DatacodeError::RuntimeError.as_i32(), 2);
        assert_eq!(DatacodeError::Panic.as_i32(), 3);
        assert_eq!(DatacodeError::ValueError.as_i32(), 4);
        assert_eq!(DatacodeError::IOError.as_i32(), 5);
        assert_eq!(DatacodeError::KeyError.as_i32(), 6);
        assert_eq!(DatacodeError::PermissionError.as_i32(), 7);
    }

    #[test]
    fn round_trips_through_i32() {
        for code in 0..=7 {
            let err = DatacodeError::try_from(code).expect("known code");
            assert_eq!(err.as_i32(), code);
        }
        assert_eq!(DatacodeError::try_from(8), Err(8));
        assert_eq!(DatacodeError::try_from(-1), Err(-1));
    }

    #[test]
    fn repr_c_enum_has_c_int_size_on_supported_targets() {
        // C enums are `int` on every supported ABI (LP64 and Windows LLP64).
        assert_eq!(core::mem::size_of::<DatacodeError>(), 4);
    }
}
