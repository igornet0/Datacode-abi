//! # datacode-abi
//!
//! Minimal, stable, C-compatible contract between the DataCode VM and external
//! native modules. This crate is the **single source of truth** for the FFI
//! layout: types, versioning, and the VM ↔ module boundary only.
//!
//! The crate is `no_std`, allocation-free, and contains **no unsafe code**. It
//! is safe to use from any crate without pulling in a runtime.
//!
//! ## Versioning
//!
//! [`AbiVersion`] is `{ major, minor }`. The VM checks compatibility with
//! [`DATACODE_ABI_VERSION`] via [`abi_compatible`] (or the richer
//! [`check_compatibility`]). Bump **minor** for additive layout changes that
//! older loaders can still tolerate; bump **major** for breaking changes.
//!
//! > **Soundness note.** Additive [`Value`](crate::AbiValue) variants are only
//! > forward-compatible when the runtime never passes a variant to a module
//! > built against an older minor version. See [`AbiValue::abi_minor`] and
//! > [`AbiValue::is_supported_by`]; a loader that accepts
//! > `module.minor < vm.minor` must gate values accordingly.
//!
//! ## Entry symbol
//!
//! Native modules should export **`datacode_module_entry`**
//! ([`DATACODE_MODULE_ENTRY_SYMBOL`]), signature [`DatacodeModuleEntryFn`]:
//! `extern "C" fn() -> *const AbiModuleDescriptor`. The VM checks
//! [`AbiModuleDescriptor::abi_version`] on that descriptor before reading tables.
//!
//! Transitional: **`datacode_module`** ([`DATACODE_MODULE_SYMBOL`]) returning
//! [`DatacodeModule`] is still supported.
//!
//! ## Invocation ABI (natives)
//!
//! Natives use [`NativeAbiFn`]: `(ctx, args_ptr, argc) -> AbiValue` — a
//! heap-style argument buffer of [`AbiValue`] (see [`value`]); the VM bridges
//! to/from internal values. ABI **1.4+** adds [`AbiValue::Table`] for VM
//! `Table` → native modules, **1.6+** adds [`AbiValue::Bytes`], **1.8+** adds
//! [`AbiValue::Date`], **1.9+** adds [`AbiValue::Duration`], and **1.11+** adds
//! [`AbiValue::Json`].
//!
//! ## Descriptor vs `register` (ABI 1.1+)
//!
//! After the ABI check, the VM branches on [`DatacodeModule::abi_version`]:
//!
//! - **`minor == 0`** — legacy **three-field** layout [`DatacodeModuleLegacy`]:
//!   only `register` is used; the VM calls it and collects
//!   `(name, NativeAbiFn)` from a capture `VmContext`. There is no static
//!   descriptor.
//! - **`minor >= 1`** — **four-field** [`DatacodeModule`]:
//!   - If [`DatacodeModule::export_table`] is **non-null**, exports are read
//!     **only** from [`AbiExportTable`] / [`AbiExport`]; **`register` is not
//!     called**.
//!   - If `export_table` is null and [`DatacodeModule::register`] is **Some**,
//!     the VM uses the same capture path as legacy (callback registration).
//!   - If both are absent, load fails.
//!
//! The `datacode_sdk` crate provides `define_module!`,
//! `define_module_descriptor!`, and `define_module_entry!` (root descriptor +
//! `datacode_module_entry`).
//!
//! ## Memory ownership
//!
//! All pointers carried by [`AbiValue`] are **borrowed for the duration of one
//! native call**. The module must never free them, and must copy data it needs
//! to keep. Values returned from a native are read by the VM immediately after
//! the call returns; the module keeps ownership of the backing storage and must
//! keep it alive at least until that read completes (the SDK's return buffer
//! documents a two-call lifetime for convenience).
//!
//! ## Thread safety
//!
//! The descriptor structs are plain data tables. They are intentionally **not**
//! `Send`/`Sync` because they contain raw pointers whose validity cannot be
//! expressed by the type system. Loaders that share them across threads must
//! guarantee that the pointed-to data is immutable and lives for the process
//! lifetime (the SDK macros do this by leaking static tables).

#![no_std]
#![deny(missing_docs)]

#[cfg(test)]
extern crate std;

pub mod error;
pub mod module;
pub mod value;
pub mod version;
pub mod vm_context;

pub use error::DatacodeError;
pub use module::{
    AbiClassDescriptor, AbiExport, AbiExportTable, AbiGlobalDescriptor, AbiModuleDescriptor,
    AbiModuleDescriptorV4, AbiNativeParamMeta, AbiOpaqueTypeDescriptor, AbiPluginHooksDescriptor,
    DatacodeModule, DatacodeModuleEntryFn, DatacodeModuleFn, DatacodeModuleLegacy,
    ABI_NATIVE_PARAM_META_SUPPORTS_NAMED_ARGS, DATACODE_MODULE_ENTRY_SYMBOL,
    DATACODE_MODULE_SYMBOL,
};
pub use value::{NativeHandle, Value as AbiValue};
pub use version::{
    abi_compatible, check_compatibility, AbiCompatibilityError, AbiVersion, DATACODE_ABI_MAJOR,
    DATACODE_ABI_MINOR, DATACODE_ABI_VERSION,
};
pub use vm_context::{NativeAbiFn, VmContext};
