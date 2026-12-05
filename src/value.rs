//! Value type on the VM ↔ module boundary. `#[repr(C)]` is required for FFI.
//!
//! A `#[repr(C)]` Rust enum is laid out like a C struct containing a C enum
//! tag followed by a union of the variant payloads. On every supported target
//! the tag is `int` (4 bytes) and the payload starts at offset 8 due to the
//! 8-byte alignment of `i64`/pointers. `include/datacode.h` mirrors this layout
//! and is verified against Rust by `tests/c_header_layout.rs`.
//!
//! ## Mutation
//!
//! `Array`, `Table`, and `Bytes` pointers refer to VM-owned buffers. Modules
//! **must treat them as read-only**. Mutating them is not part of the contract
//! and may corrupt VM state.

use core::ffi::{c_char, c_void};

/// Opaque handle for an object/dictionary managed by the VM or a module.
pub type NativeHandle = *mut c_void;

/// ABI value.
///
/// Pointers and strings from the VM are valid for the **duration of the native
/// call only**. A module must copy anything it needs to keep.
///
/// ## Forward compatibility
///
/// Variants are additive between minor versions. A loader that accepts
/// `module.minor < host.minor` must not pass a variant introduced after the
/// module's minor (see [`Value::abi_minor`]); an older Rust module's enum simply
/// has no discriminant for it, and observing an unknown discriminant is
/// undefined behaviour.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub enum Value {
    /// 64-bit signed integer.
    Int(i64),
    /// 64-bit IEEE-754 float.
    Float(f64),
    /// Boolean. C producers must emit exactly `0` or `1`.
    Bool(bool),
    /// UTF-8, null-terminated string. Not owned; valid for the call only.
    Str(*const c_char),
    /// Null / absence of a value.
    Null,
    /// Array elements. Read-only; pointer valid for the call.
    Array(*mut Value, usize),
    /// Opaque VM object (dict) handle.
    Object(NativeHandle),
    /// Opaque plugin-owned object; `tag`/`id` semantics are defined only by the
    /// plugin (VM core is domain-neutral). ABI **1.3+**.
    PluginOpaque {
        /// Plugin-defined type tag.
        tag: u8,
        /// Plugin-defined object identifier.
        id: u64,
    },
    /// Tabular data: `headers_len` column names (`Str`), then `rows * cols`
    /// cell values row-major. Read-only; pointers valid for the call. ABI
    /// **1.4+**.
    Table {
        /// Column headers (`Str` values), length `headers_len`.
        headers: *mut Value,
        /// Number of column headers.
        headers_len: usize,
        /// Row-major cells, length `rows * cols`.
        cells: *mut Value,
        /// Number of rows.
        rows: usize,
        /// Number of columns.
        cols: usize,
    },
    /// Raw bytes (e.g. `read_file_bin`). Read-only; pointer valid for the call.
    /// ABI **1.6+**.
    Bytes {
        /// Byte buffer pointer.
        ptr: *const u8,
        /// Byte buffer length.
        len: usize,
    },
    /// Wall-clock instant: Unix seconds, subsecond nanoseconds, and UTC offset
    /// in seconds (east positive). ABI **1.8+**.
    Date {
        /// Unix seconds.
        secs: i64,
        /// Subsecond nanoseconds.
        nanos: u32,
        /// UTC offset in seconds (east positive).
        offset_secs: i32,
    },
    /// Signed span: whole seconds + subsecond nanoseconds. ABI **1.9+**.
    Duration {
        /// Whole seconds.
        secs: i64,
        /// Subsecond nanoseconds.
        nanos: i32,
    },
    /// UTF-8 JSON text (ABI **1.11+**). The VM parses it into a native value
    /// (objects/arrays/strings/numbers/booleans/null) immediately after the
    /// call. The pointer must stay valid until the native returns; the VM does
    /// not free it.
    Json(*const c_char),
}

impl Value {
    /// ABI minor version that introduced this variant.
    ///
    /// Loaders can use this to avoid passing newer variants to older modules.
    #[must_use]
    pub const fn abi_minor(&self) -> u16 {
        match self {
            Self::Int(_)
            | Self::Float(_)
            | Self::Bool(_)
            | Self::Str(_)
            | Self::Null
            | Self::Array(..)
            | Self::Object(_) => 0,
            Self::PluginOpaque { .. } => 3,
            Self::Table { .. } => 4,
            Self::Bytes { .. } => 6,
            Self::Date { .. } => 8,
            Self::Duration { .. } => 9,
            Self::Json(_) => 11,
        }
    }

    /// `true` when a module built for `module_minor` has this variant in its
    /// compiled enum definition.
    #[must_use]
    pub const fn is_supported_by(&self, module_minor: u16) -> bool {
        self.abi_minor() <= module_minor
    }

    /// Stable symbolic name of the variant (for diagnostics and tests).
    #[must_use]
    pub const fn tag_name(&self) -> &'static str {
        match self {
            Self::Int(_) => "Int",
            Self::Float(_) => "Float",
            Self::Bool(_) => "Bool",
            Self::Str(_) => "Str",
            Self::Null => "Null",
            Self::Array(..) => "Array",
            Self::Object(_) => "Object",
            Self::PluginOpaque { .. } => "PluginOpaque",
            Self::Table { .. } => "Table",
            Self::Bytes { .. } => "Bytes",
            Self::Date { .. } => "Date",
            Self::Duration { .. } => "Duration",
            Self::Json(_) => "Json",
        }
    }

    /// `true` for [`Value::Null`].
    #[must_use]
    pub const fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{align_of, size_of};

    fn offset_of_field<T, U>(base: &T, field: &U) -> usize {
        field as *const U as usize - base as *const T as usize
    }

    #[test]
    fn variant_minor_versions_are_documented_and_monotonic() {
        assert_eq!(Value::Null.abi_minor(), 0);
        assert_eq!(Value::PluginOpaque { tag: 0, id: 0 }.abi_minor(), 3);
        assert_eq!(
            Value::Table {
                headers: core::ptr::null_mut(),
                headers_len: 0,
                cells: core::ptr::null_mut(),
                rows: 0,
                cols: 0,
            }
            .abi_minor(),
            4
        );
        assert_eq!(
            Value::Bytes {
                ptr: core::ptr::null(),
                len: 0
            }
            .abi_minor(),
            6
        );
        assert_eq!(
            Value::Date {
                secs: 0,
                nanos: 0,
                offset_secs: 0
            }
            .abi_minor(),
            8
        );
        assert_eq!(Value::Duration { secs: 0, nanos: 0 }.abi_minor(), 9);
        assert_eq!(Value::Json(core::ptr::null()).abi_minor(), 11);
    }

    #[test]
    fn support_predicate_respects_module_minor() {
        let plugin = Value::PluginOpaque { tag: 1, id: 2 };
        assert!(!plugin.is_supported_by(2));
        assert!(plugin.is_supported_by(3));
        assert!(plugin.is_supported_by(15));
    }

    #[test]
    fn tag_names_are_unique_per_variant() {
        let values = [
            Value::Int(1),
            Value::Float(1.0),
            Value::Bool(true),
            Value::Str(core::ptr::null()),
            Value::Null,
            Value::Array(core::ptr::null_mut(), 0),
            Value::Object(core::ptr::null_mut()),
            Value::PluginOpaque { tag: 0, id: 0 },
            Value::Table {
                headers: core::ptr::null_mut(),
                headers_len: 0,
                cells: core::ptr::null_mut(),
                rows: 0,
                cols: 0,
            },
            Value::Bytes {
                ptr: core::ptr::null(),
                len: 0,
            },
            Value::Date {
                secs: 0,
                nanos: 0,
                offset_secs: 0,
            },
            Value::Duration { secs: 0, nanos: 0 },
            Value::Json(core::ptr::null()),
        ];
        let mut names: std::vec::Vec<&str> = values.iter().map(Value::tag_name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), values.len());
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn repr_c_layout_matches_c_tagged_union() {
        // Tag is a C enum (`int`, 4 bytes); payload is 8-byte aligned.
        assert_eq!(size_of::<Value>(), 48);
        assert_eq!(align_of::<Value>(), 8);

        let int = Value::Int(7);
        assert_eq!(
            offset_of_field(
                &int,
                match &int {
                    Value::Int(v) => v,
                    _ => unreachable!(),
                }
            ),
            8
        );

        let array = Value::Array(core::ptr::null_mut(), 3);
        match &array {
            Value::Array(ptr, len) => {
                assert_eq!(offset_of_field(&array, ptr), 8);
                assert_eq!(offset_of_field(&array, len), 16);
            }
            _ => unreachable!(),
        }

        let table = Value::Table {
            headers: core::ptr::null_mut(),
            headers_len: 0,
            cells: core::ptr::null_mut(),
            rows: 0,
            cols: 0,
        };
        match &table {
            Value::Table {
                headers,
                headers_len,
                cells,
                rows,
                cols,
            } => {
                assert_eq!(offset_of_field(&table, headers), 8);
                assert_eq!(offset_of_field(&table, headers_len), 16);
                assert_eq!(offset_of_field(&table, cells), 24);
                assert_eq!(offset_of_field(&table, rows), 32);
                assert_eq!(offset_of_field(&table, cols), 40);
            }
            _ => unreachable!(),
        }
    }
}
