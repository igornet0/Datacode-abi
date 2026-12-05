//! Native module entry point and descriptor tables.
//!
//! ## Ownership and lifetime
//!
//! Every name pointer in these tables must point to a null-terminated UTF-8
//! string that stays valid for the **entire lifetime of the loaded module**.
//! The VM copies names while loading, but the contract allows loaders to keep
//! referencing them, and a descriptor may be queried more than once.
//!
//! Table pointers (`functions`, `classes`, `globals`, …) must remain valid for
//! the module lifetime as well. The SDK macros achieve this by pointing at
//! `'static` data and leaking a single descriptor allocation.

use core::ffi::c_char;

use crate::version::AbiVersion;
use crate::vm_context::{NativeAbiFn, VmContext};

/// One exported native function in a static table (`#[repr(C)]`).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiExport {
    /// UTF-8 export name, null-terminated; not owned by the VM.
    pub name: *const c_char,
    /// Trampoline with ABI [`NativeAbiFn`].
    pub func: NativeAbiFn,
    /// Arity (argument count); `usize::MAX` may mean varargs in future.
    pub arity: usize,
    /// Reserved flags (0 = none).
    pub flags: u32,
}

impl AbiExport {
    /// Construct an export row. `name` must be a null-terminated string that
    /// lives for the module lifetime.
    #[must_use]
    pub const fn new(name: *const c_char, func: NativeAbiFn, arity: usize, flags: u32) -> Self {
        Self {
            name,
            func,
            arity,
            flags,
        }
    }
}

/// Legacy nested table: **only** flat function exports (used inside
/// [`DatacodeModule`]).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiExportTable {
    /// Pointer to an array of `exports_len` rows.
    pub exports: *const AbiExport,
    /// Number of rows in `exports`.
    pub exports_len: usize,
}

/// Class export: name + method table (same row shape as [`AbiExport`]).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiClassDescriptor {
    /// Class name (UTF-8, null-terminated).
    pub name: *const c_char,
    /// Method rows; names are relative to the class.
    pub methods: *const AbiExport,
    /// Number of methods.
    pub methods_len: usize,
}

/// Module-level global binding (getter trampoline).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiGlobalDescriptor {
    /// Global name (UTF-8, null-terminated).
    pub name: *const c_char,
    /// Getter receiving `(ctx, null, 0)`.
    pub getter: NativeAbiFn,
    /// Reserved flags (0 = none).
    pub flags: u32,
}

/// Per-export metadata for **native** exports (functions + class methods, not
/// globals). ABI **1.5+**.
///
/// Parallel array: index `i` matches the `i`-th native export in descriptor
/// order (functions, then class methods in order).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiNativeParamMeta {
    /// Ordered UTF-8 parameter names; pointers valid for module lifetime.
    pub param_names: *const *const c_char,
    /// Number of parameter names.
    pub param_names_len: usize,
    /// Bit flags; see [`ABI_NATIVE_PARAM_META_SUPPORTS_NAMED_ARGS`].
    pub flags: u32,
}

/// Flag: the export accepts keyword/named arguments.
pub const ABI_NATIVE_PARAM_META_SUPPORTS_NAMED_ARGS: u32 = 1;

/// Optional UTF-8 export **names** for VM plugin hooks (not function pointers).
///
/// Null means "use the VM default name". ABI **1.5+**; pointed to from
/// [`AbiModuleDescriptor::plugin_hooks`].
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiPluginHooksDescriptor {
    /// Export name used for tag-routed `native_plugin_call`.
    pub native_plugin_call: *const c_char,
    /// Export name used for `opaque_type_name`.
    pub opaque_type_name: *const c_char,
    /// Export name used for `opaque_display`.
    pub opaque_display: *const c_char,
    /// Export name used for `dataset_len`.
    pub dataset_len: *const c_char,
    /// Export name used for `opaque_binop`.
    pub opaque_binop: *const c_char,
    /// Export called on run teardown (program end or error). ABI **1.14+**.
    ///
    /// Must be idempotent and must not depend on a live VM context.
    pub cleanup: *const c_char,
}

/// Describes methods on a `PluginOpaque` `tag` (documentation / future
/// dispatch). ABI **1.5+**.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiOpaqueTypeDescriptor {
    /// Plugin-defined type tag.
    pub type_tag: u8,
    /// Name returned by `typeof` for this tag.
    pub type_name: *const c_char,
    /// Optional methods (reserved).
    pub methods: *const AbiExport,
    /// Number of methods.
    pub methods_len: usize,
}

/// Root layout for [`AbiModuleDescriptor`] for modules **before** ABI 1.5
/// (minor < 5). Do not read past `globals_len`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiModuleDescriptorV4 {
    /// Module ABI version.
    pub abi_version: AbiVersion,
    /// Module name (UTF-8, null-terminated); may be null.
    pub name: *const c_char,
    /// Flat function exports.
    pub functions: *const AbiExport,
    /// Number of flat function exports.
    pub functions_len: usize,
    /// Class exports.
    pub classes: *const AbiClassDescriptor,
    /// Number of class exports.
    pub classes_len: usize,
    /// Module-level globals.
    pub globals: *const AbiGlobalDescriptor,
    /// Number of globals.
    pub globals_len: usize,
}

/// Root module descriptor returned from
/// [`DATACODE_MODULE_ENTRY_SYMBOL`] (production path).
///
/// The VM reads this **only** (no `register` callback). [`AbiVersion`] is
/// checked before use. For `abi_version.minor < 5`, only the first eight fields
/// (the [`AbiModuleDescriptorV4`] prefix) may be read.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct AbiModuleDescriptor {
    /// Module ABI version.
    pub abi_version: AbiVersion,
    /// Module name (UTF-8, null-terminated); may be null.
    pub name: *const c_char,
    /// Flat function exports.
    pub functions: *const AbiExport,
    /// Number of flat function exports.
    pub functions_len: usize,
    /// Class exports.
    pub classes: *const AbiClassDescriptor,
    /// Number of class exports.
    pub classes_len: usize,
    /// Module-level globals.
    pub globals: *const AbiGlobalDescriptor,
    /// Number of globals.
    pub globals_len: usize,
    /// ABI 1.5+: parallel to native exports only (functions + class methods,
    /// same order as flattened); null or len 0 = none.
    pub native_param_metas: *const AbiNativeParamMeta,
    /// Number of native param metadata rows.
    pub native_param_metas_len: usize,
    /// ABI 1.5+: optional override table for export names used as plugin hooks.
    pub plugin_hooks: *const AbiPluginHooksDescriptor,
    /// ABI 1.5+: optional opaque-type tables (for documentation / tooling).
    pub opaque_types: *const AbiOpaqueTypeDescriptor,
    /// Number of opaque type rows.
    pub opaque_types_len: usize,
}

impl AbiModuleDescriptor {
    /// `true` when the descriptor declares ABI 1.5+ and the trailing fields are
    /// safe to read.
    #[must_use]
    pub const fn has_extended_fields(&self) -> bool {
        self.abi_version.minor >= 5
    }
}

/// Layout for modules built against ABI **1.0** only (`abi_version.minor == 0`):
/// three fields. The VM must interpret `module_ptr` as this type when
/// `abi_version.minor == 0`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DatacodeModuleLegacy {
    /// Module ABI version (`minor == 0`).
    pub abi_version: AbiVersion,
    /// Module name (UTF-8, null-terminated); may be null.
    pub name: *const c_char,
    /// VM calls this after the ABI check; the module registers functions via
    /// [`VmContext::register_native`].
    pub register: extern "C" fn(*mut VmContext),
}

/// Module descriptor returned from [`DATACODE_MODULE_SYMBOL`] for ABI **1.1+**
/// (`minor >= 1`).
///
/// - If `export_table` is non-null, the VM reads exports from
///   [`AbiExportTable`] only and **does not** call `register`.
/// - If `export_table` is null and `register` is non-null, the VM uses the
///   legacy registration path (capture `register_native` calls).
/// - If both are null/empty, loading fails.
///
/// Note: this struct is intentionally **not** `Send`/`Sync` even though the
/// fields look like plain data. The pointers are borrows of module-lifetime
/// storage, and a type-level `Send`/`Sync` claim would let safe code share
/// arbitrary descriptors whose pointees may be mutated. Loaders that need to
/// move descriptors between threads should keep them behind a descriptor-
/// specific wrapper with a documented immutability invariant.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DatacodeModule {
    /// Module ABI version.
    pub abi_version: AbiVersion,
    /// Module name (UTF-8, null-terminated); may be null.
    pub name: *const c_char,
    /// Static flat export table; null to use `register` instead.
    pub export_table: *const AbiExportTable,
    /// Null = descriptor-only module; `Some` = registration callback (optional
    /// with 1.1+).
    pub register: Option<extern "C" fn(*mut VmContext)>,
}

/// Symbol for [`DatacodeModule`] entry (legacy / transitional).
pub const DATACODE_MODULE_SYMBOL: &str = "datacode_module";

/// Preferred production entry: returns root [`AbiModuleDescriptor`] directly.
pub const DATACODE_MODULE_ENTRY_SYMBOL: &str = "datacode_module_entry";

/// Entry: `datacode_module()` → [`DatacodeModule`] wrapper.
pub type DatacodeModuleFn = extern "C" fn() -> *const DatacodeModule;

/// Entry: `datacode_module_entry()` → root descriptor (no wrapper).
pub type DatacodeModuleEntryFn = extern "C" fn() -> *const AbiModuleDescriptor;

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, offset_of, size_of};

    #[test]
    fn export_table_is_two_word_sized_fields() {
        assert_eq!(size_of::<AbiExportTable>(), 2 * size_of::<usize>());
        assert_eq!(offset_of!(AbiExportTable, exports), 0);
        assert_eq!(offset_of!(AbiExportTable, exports_len), size_of::<usize>());
    }

    #[test]
    fn module_descriptor_prefix_is_layout_compatible_with_v4() {
        assert_eq!(
            offset_of!(AbiModuleDescriptor, abi_version),
            offset_of!(AbiModuleDescriptorV4, abi_version)
        );
        assert_eq!(
            offset_of!(AbiModuleDescriptor, globals_len),
            offset_of!(AbiModuleDescriptorV4, globals_len)
        );
        assert_eq!(
            size_of::<AbiModuleDescriptorV4>(),
            offset_of!(AbiModuleDescriptor, native_param_metas)
        );
        assert!(size_of::<AbiModuleDescriptor>() > size_of::<AbiModuleDescriptorV4>());
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn struct_offsets_match_c_layout() {
        assert_eq!(size_of::<AbiExport>(), 32);
        assert_eq!(offset_of!(AbiExport, name), 0);
        assert_eq!(offset_of!(AbiExport, func), 8);
        assert_eq!(offset_of!(AbiExport, arity), 16);
        assert_eq!(offset_of!(AbiExport, flags), 24);

        assert_eq!(size_of::<AbiClassDescriptor>(), 24);
        assert_eq!(offset_of!(AbiClassDescriptor, name), 0);
        assert_eq!(offset_of!(AbiClassDescriptor, methods), 8);
        assert_eq!(offset_of!(AbiClassDescriptor, methods_len), 16);

        assert_eq!(size_of::<AbiGlobalDescriptor>(), 24);
        assert_eq!(offset_of!(AbiGlobalDescriptor, name), 0);
        assert_eq!(offset_of!(AbiGlobalDescriptor, getter), 8);
        assert_eq!(offset_of!(AbiGlobalDescriptor, flags), 16);

        assert_eq!(size_of::<AbiNativeParamMeta>(), 24);
        assert_eq!(offset_of!(AbiNativeParamMeta, param_names), 0);
        assert_eq!(offset_of!(AbiNativeParamMeta, param_names_len), 8);
        assert_eq!(offset_of!(AbiNativeParamMeta, flags), 16);

        assert_eq!(size_of::<AbiPluginHooksDescriptor>(), 48);
        assert_eq!(offset_of!(AbiPluginHooksDescriptor, native_plugin_call), 0);
        assert_eq!(offset_of!(AbiPluginHooksDescriptor, cleanup), 40);

        assert_eq!(size_of::<AbiOpaqueTypeDescriptor>(), 32);
        assert_eq!(offset_of!(AbiOpaqueTypeDescriptor, type_tag), 0);
        assert_eq!(offset_of!(AbiOpaqueTypeDescriptor, type_name), 8);
        assert_eq!(offset_of!(AbiOpaqueTypeDescriptor, methods), 16);
        assert_eq!(offset_of!(AbiOpaqueTypeDescriptor, methods_len), 24);

        assert_eq!(size_of::<AbiModuleDescriptorV4>(), 64);
        assert_eq!(size_of::<AbiModuleDescriptor>(), 104);
        assert_eq!(offset_of!(AbiModuleDescriptor, native_param_metas), 64);
        assert_eq!(offset_of!(AbiModuleDescriptor, plugin_hooks), 80);
        assert_eq!(offset_of!(AbiModuleDescriptor, opaque_types), 88);

        assert_eq!(size_of::<DatacodeModule>(), 32);
        assert_eq!(offset_of!(DatacodeModule, abi_version), 0);
        assert_eq!(offset_of!(DatacodeModule, name), 8);
        assert_eq!(offset_of!(DatacodeModule, export_table), 16);
        assert_eq!(offset_of!(DatacodeModule, register), 24);

        assert_eq!(size_of::<DatacodeModuleLegacy>(), 24);
        assert_eq!(offset_of!(DatacodeModuleLegacy, register), 16);
    }

    #[test]
    fn all_structs_are_pointer_aligned_or_better() {
        assert!(align_of::<AbiExport>() >= align_of::<usize>());
        assert!(align_of::<AbiModuleDescriptor>() >= align_of::<usize>());
        assert!(align_of::<DatacodeModule>() >= align_of::<usize>());
    }
}
