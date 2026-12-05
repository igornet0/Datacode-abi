//! Bridge from a module to the VM: allocation, error reporting, registration,
//! and host services.
//!
//! [`VmContext`] is constructed by the VM. Modules only ever receive a pointer
//! to it (through `register` or as the first argument of a native call) and
//! must not retain that pointer after the callback returns.
//!
//! ## Pointer lifetime
//!
//! * `resolve_write_path` and `to_json` return pointers **owned by the VM** and
//!   valid only until the next call on the same thread. Copy the data before
//!   making another VM call.
//! * `alloc` returns memory owned by the VM allocator. There is intentionally
//!   no matching `free` in the ABI: allocations made through it are expected to
//!   live for the duration of the call (or be handed to the VM). Prefer Rust
//!   allocations for module-internal state.
//!
//! ## Thread safety
//!
//! `VmContext` is plain function pointers plus no state, so it is `Copy`. The
//! **callbacks themselves are not guaranteed to be thread-safe**: the VM
//! installs thread-local state behind them. Treat a `VmContext` as valid only
//! on the thread that supplied it.

use core::ffi::c_char;

use crate::error::DatacodeError;
use crate::value::Value as AbiValue;

/// Native function signature exported by a module via ABI.
///
/// `ctx` is the VM context for the current call, `args` points to `argc`
/// contiguous [`AbiValue`]s (null when `argc == 0`), and the return value is
/// converted by the VM immediately after the call.
///
/// # Safety
///
/// This is a function pointer whose *caller* (the VM or a host embedding the
/// ABI) must uphold the pointer contract: `ctx` must be a valid `VmContext`,
/// `args` must be null or point to `argc` initialized values, and the returned
/// value must be a valid [`AbiValue`]. The SDK only creates trampolines that
/// uphold this contract. Calling a `NativeAbiFn` with arbitrary pointers from
/// safe Rust is unsound, which is why the type is treated as an FFI boundary
/// even though the pointer type itself is not `unsafe fn` (changing that would
/// break the VM's loader ABI).
pub type NativeAbiFn = extern "C" fn(*mut VmContext, *const AbiValue, usize) -> AbiValue;

/// Context passed to `register` and to every ABI native call.
///
/// Fields are part of the C ABI. The first three fields are present since ABI
/// 1.0; the remaining callbacks were appended in later minors. A module must
/// only read fields it declared support for in its descriptor version.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VmContext {
    /// Allocate via the VM allocator. Returns null on failure or for `size == 0`.
    pub alloc: extern "C" fn(size: usize) -> *mut u8,
    /// Report an error to the VM; the VM turns it into `try/catch`.
    ///
    /// `msg` is UTF-8, null-terminated, and may be null. It is copied by the VM
    /// before the callback returns.
    pub throw_error: extern "C" fn(code: DatacodeError, msg: *const c_char),
    /// Register a native function. Called by a module from `register()`.
    ///
    /// `name` is UTF-8, null-terminated. The VM copies the name during the
    /// call; nevertheless modules must keep the name alive for at least the
    /// duration of `register()`.
    pub register_native: extern "C" fn(*mut VmContext, name: *const c_char, func: NativeAbiFn),
    /// Check a VM permission before a privileged operation (ABI **1.10+**).
    ///
    /// `permission` is a UTF-8, null-terminated key such as `"net.browser"` or
    /// `"net.http"`. Returns `true` when the current policy allows the
    /// operation. Modules **must** call this before performing privileged work;
    /// the VM cannot intercept work done by a native module that ignores this
    /// callback.
    pub check_permission: extern "C" fn(*const c_char) -> bool,
    /// Resolve a user-supplied file path for writing (ABI **1.12+**).
    ///
    /// Returns a null-terminated path owned by the VM and valid until the next
    /// call on this thread, or null when the host sandbox denies the write.
    /// Modules that write files must call this instead of using the raw path so
    /// session folders and quotas keep working.
    pub resolve_write_path: extern "C" fn(*const c_char) -> *const c_char,
    /// Serialize an ABI value (including `Object` handles) to JSON (ABI
    /// **1.13+**).
    ///
    /// Returns a null-terminated UTF-8 JSON string owned by the VM and valid
    /// until the next call on this thread, or null when the value cannot be
    /// serialized. Modules use this to read structured options without knowing
    /// VM-internal object layouts.
    pub to_json: extern "C" fn(*const AbiValue) -> *const c_char,
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::offset_of;

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn vm_context_field_order_is_stable() {
        assert_eq!(offset_of!(VmContext, alloc), 0);
        assert_eq!(offset_of!(VmContext, throw_error), 8);
        assert_eq!(offset_of!(VmContext, register_native), 16);
        assert_eq!(offset_of!(VmContext, check_permission), 24);
        assert_eq!(offset_of!(VmContext, resolve_write_path), 32);
        assert_eq!(offset_of!(VmContext, to_json), 40);
        assert_eq!(core::mem::size_of::<VmContext>(), 48);
    }

    #[test]
    fn context_is_copy_and_size_is_pointer_rounded() {
        fn assert_copy<T: Copy>() {}
        assert_copy::<VmContext>();
        assert_eq!(
            core::mem::size_of::<VmContext>() % core::mem::align_of::<usize>(),
            0
        );
    }
}
