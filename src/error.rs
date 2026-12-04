//! Error codes on the VM ↔ module boundary. VM maps them to try/catch.

/// Error codes passed from module to VM.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatacodeError {
    Ok = 0,
    TypeError = 1,
    RuntimeError = 2,
    Panic = 3,
    /// Invalid argument value (`ValueError:` in DataCode). ABI **1.15+**.
    ValueError = 4,
    /// I/O or browser/network failure (`IOError:`). ABI **1.15+**.
    IOError = 5,
    /// Missing key / attribute (`KeyError:`). ABI **1.15+**.
    KeyError = 6,
    /// Denied by the host policy (`PermissionError:`). ABI **1.15+**.
    PermissionError = 7,
}
