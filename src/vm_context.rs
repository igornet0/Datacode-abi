//! Bridge from module to VM: alloc, throw_error, register_native only.

use std::ffi::c_char;

use crate::error::DatacodeError;
use crate::value::Value as AbiValue;

/// Native function signature exported by a module via ABI.
pub type NativeAbiFn = extern "C" fn(*mut VmContext, *const AbiValue, usize) -> AbiValue;

/// Context passed to `register` and to every ABI native call.
#[repr(C)]
pub struct VmContext {
    /// Allocate via VM allocator. Returns null on failure.
    pub alloc: extern "C" fn(size: usize) -> *mut u8,
    /// Report error to VM; VM turns it into try/catch. msg: UTF-8, null-terminated; may be null.
    pub throw_error: extern "C" fn(code: DatacodeError, msg: *const c_char),
    /// Register a native function. Called by module from register().
    pub register_native: extern "C" fn(*mut VmContext, name: *const c_char, func: NativeAbiFn),
    /// Check a VM permission before a privileged operation (ABI **1.10+**).
    ///
    /// `permission` is a UTF-8, null-terminated key such as `"net.browser"` or `"net.http"`.
    /// Returns `true` when the current policy allows the operation. Modules **must** call this
    /// before performing privileged work; the VM cannot intercept work done by a native module
    /// that ignores this callback.
    pub check_permission: extern "C" fn(*const c_char) -> bool,
    /// Resolve a user-supplied file path for writing (ABI **1.12+**).
    ///
    /// Returns a null-terminated path owned by the VM and valid until the next call,
    /// or null when the host sandbox denies the write. Modules that write files must
    /// call this instead of using the raw path, so `websocket` session folders and
    /// quotas keep working.
    pub resolve_write_path: extern "C" fn(*const c_char) -> *const c_char,
    /// Serialize an ABI value (including `Object` handles) to JSON (ABI **1.13+**).
    ///
    /// Returns a null-terminated UTF-8 JSON string owned by the VM and valid until
    /// the next call, or null when the value cannot be serialized. Modules use this
    /// to read structured options without knowing VM-internal object layouts.
    pub to_json: extern "C" fn(*const crate::value::Value) -> *const c_char,
}
