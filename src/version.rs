//! ABI version and compatibility rules.

use core::fmt;

/// Contract version (major.minor). Two `u16`s — C/FFI compatible.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AbiVersion {
    /// Breaking-change track. Modules and the VM must agree on this value.
    pub major: u16,
    /// Additive-change track. A module may target an older minor than the VM.
    pub minor: u16,
}

impl AbiVersion {
    /// Construct a version.
    #[must_use]
    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    /// `true` when a module built for `self` can run on `host`.
    ///
    /// The rule is: same major and `self.minor <= host.minor`. This is the
    /// loader-level rule; see [`check_compatibility`] for diagnostics and the
    /// crate-level note about value-variant gating.
    #[must_use]
    pub const fn is_compatible_with(self, host: Self) -> bool {
        self.major == host.major && self.minor <= host.minor
    }
}

impl fmt::Display for AbiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Human-readable reason why a module cannot run on a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiCompatibilityError {
    /// Version declared by the module.
    pub module: AbiVersion,
    /// Version of the running VM.
    pub host: AbiVersion,
}

impl fmt::Display for AbiCompatibilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.module.major != self.host.major {
            write!(
                f,
                "ABI major mismatch: module {} vs host {}",
                self.module, self.host
            )
        } else {
            write!(
                f,
                "ABI minor too new: module {} is newer than host {}",
                self.module, self.host
            )
        }
    }
}

/// Check a module version against a host version, returning a typed error
/// suitable for user-facing diagnostics.
///
/// # Errors
///
/// Returns [`AbiCompatibilityError`] when majors differ or the module minor is
/// newer than the host minor.
pub fn check_compatibility(
    module: &AbiVersion,
    host: &AbiVersion,
) -> Result<(), AbiCompatibilityError> {
    if abi_compatible(module, host) {
        Ok(())
    } else {
        Err(AbiCompatibilityError {
            module: *module,
            host: *host,
        })
    }
}

/// Current `datacode-abi` major version.
pub const DATACODE_ABI_MAJOR: u16 = 1;

/// Current `datacode-abi` minor version.
pub const DATACODE_ABI_MINOR: u16 = 16;

/// Current `datacode-abi` version. Bump major on incompatible ABI changes.
///
/// Minor 2+: root [`crate::module::AbiModuleDescriptor`],
/// [`DATACODE_MODULE_ENTRY_SYMBOL`](crate::DATACODE_MODULE_ENTRY_SYMBOL),
/// class/global tables.
/// Minor 3+: [`Value::PluginOpaque`](crate::AbiValue::PluginOpaque) for opaque
/// plugin handles (`tag` + `id`).
/// Minor 4+: [`Value::Table`](crate::AbiValue::Table) for VM `Table` → native
/// modules (headers + row-major cells).
/// Minor 5+: [`crate::module::AbiModuleDescriptor`] trailing fields — native
/// param metadata, optional plugin hook names, opaque type tables.
/// Minor 6+: [`Value::Bytes`](crate::AbiValue::Bytes) for dense byte buffers
/// (`read_file_bin`) without per-byte [`Value::Array`](crate::AbiValue::Array)
/// materialization.
/// Minor 8+: [`Value::Date`](crate::AbiValue::Date) for `DateTime<FixedOffset>`
/// (secs, nanos, offset_secs).
/// Minor 9+: [`Value::Duration`](crate::AbiValue::Duration) (signed wall-clock
/// span: secs, nanos).
/// Minor 10+: [`crate::VmContext::check_permission`] — modules must ask the VM
/// before privileged work.
/// Minor 11+: [`Value::Json`](crate::AbiValue::Json) — composite JSON return
/// values.
/// Minor 12+: [`crate::VmContext::resolve_write_path`] — host sandbox path
/// resolution.
/// Minor 13+: [`crate::VmContext::to_json`] — structured ABI values (including
/// objects) as JSON.
/// Minor 14+: [`crate::AbiPluginHooksDescriptor::cleanup`] — run-teardown hook.
/// Minor 15+: richer [`crate::DatacodeError`] variants (`ValueError`, `IOError`,
/// `KeyError`, `PermissionError`).
pub const DATACODE_ABI_VERSION: AbiVersion =
    AbiVersion::new(DATACODE_ABI_MAJOR, DATACODE_ABI_MINOR);

/// Compatible iff same major and `module.minor <= vm.minor`.
#[inline]
#[must_use]
pub fn abi_compatible(module: &AbiVersion, vm: &AbiVersion) -> bool {
    module.is_compatible_with(*vm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    #[test]
    fn same_major_older_minor_is_compatible() {
        assert!(abi_compatible(
            &AbiVersion::new(1, 0),
            &AbiVersion::new(1, 15)
        ));
        assert!(abi_compatible(
            &AbiVersion::new(1, 15),
            &AbiVersion::new(1, 15)
        ));
    }

    #[test]
    fn major_mismatch_is_rejected() {
        assert!(!abi_compatible(
            &AbiVersion::new(2, 0),
            &AbiVersion::new(1, 15)
        ));
        assert!(!abi_compatible(
            &AbiVersion::new(1, 0),
            &AbiVersion::new(2, 0)
        ));
    }

    #[test]
    fn newer_module_minor_is_rejected() {
        assert!(!abi_compatible(
            &AbiVersion::new(1, 16),
            &AbiVersion::new(1, 15)
        ));
    }

    #[test]
    fn diagnostics_distinguish_major_and_minor() {
        let major = check_compatibility(&AbiVersion::new(2, 0), &AbiVersion::new(1, 15))
            .expect_err("major mismatch");
        assert!(major.to_string().contains("major mismatch"));

        let minor = check_compatibility(&AbiVersion::new(1, 16), &AbiVersion::new(1, 15))
            .expect_err("minor mismatch");
        assert!(minor.to_string().contains("minor too new"));
    }

    #[test]
    fn current_version_is_consistent_with_components() {
        assert_eq!(DATACODE_ABI_VERSION.major, DATACODE_ABI_MAJOR);
        assert_eq!(DATACODE_ABI_VERSION.minor, DATACODE_ABI_MINOR);
    }
}
