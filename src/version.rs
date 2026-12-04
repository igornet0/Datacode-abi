//! ABI version and compatibility.

/// Contract version (major.minor). Two u16s — C/FFI compatible.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiVersion {
    pub major: u16,
    pub minor: u16,
}

/// Current datacode-abi version. Bump major on incompatible ABI changes.
/// Minor 2+: root [`crate::module::AbiModuleDescriptor`], [`DATACODE_MODULE_ENTRY_SYMBOL`], class/global tables.
/// Minor 3+: [`Value::PluginOpaque`] for opaque plugin handles (`tag` + `id`).
/// Minor 4+: [`Value::Table`] for VM `Table` → native modules (headers + row-major cells).
/// Minor 5+: [`crate::module::AbiModuleDescriptor`] trailing fields — native param metadata, optional plugin hook names, opaque type tables.
/// Minor 6+: [`Value::Bytes`] for dense byte buffers (`read_file_bin`) without per-byte [`Value::Array`] materialization.
/// Minor 8+: [`Value::Date`] for `DateTime<FixedOffset>` (secs, nanos, offset_secs).
/// Minor 9+: [`Value::Duration`] (signed wall-clock span: secs, nanos).
/// Minor 10+: [`crate::VmContext::check_permission`] — modules must ask the VM before privileged work.
/// Minor 11+: [`Value::Json`] — composite JSON return values.
/// Minor 12+: [`crate::VmContext::resolve_write_path`] — host sandbox path resolution.
/// Minor 13+: [`crate::VmContext::to_json`] — structured ABI values (including objects) as JSON.
/// Minor 14+: [`crate::AbiPluginHooksDescriptor::cleanup`] — run-teardown hook.
/// Minor 15+: richer [`crate::DatacodeError`] variants (`ValueError`, `IOError`, `KeyError`, `PermissionError`).
pub const DATACODE_ABI_VERSION: AbiVersion = AbiVersion { major: 1, minor: 15 };

/// Compatible iff same major and module.minor <= vm.minor.
#[inline]
pub fn abi_compatible(module: &AbiVersion, vm: &AbiVersion) -> bool {
    module.major == vm.major && module.minor <= vm.minor
}
