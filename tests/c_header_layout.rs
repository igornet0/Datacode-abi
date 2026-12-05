//! Verifies that `include/datacode.h` has the same layout as the Rust ABI.
//!
//! The test compiles a small C program against the header, asks it for
//! `sizeof`/`offsetof` values, and compares them with the Rust definitions on
//! the host target. It also performs a C++ syntax check when a C++ compiler is
//! available. When no compiler is installed the test exits successfully with a
//! diagnostic (CI installs `cc` explicitly).

use std::collections::HashMap;
use std::mem::{offset_of, size_of};
use std::path::{Path, PathBuf};
use std::process::Command;

use datacode_abi::{
    AbiClassDescriptor, AbiExport, AbiExportTable, AbiGlobalDescriptor, AbiModuleDescriptor,
    AbiModuleDescriptorV4, AbiNativeParamMeta, AbiOpaqueTypeDescriptor, AbiPluginHooksDescriptor,
    AbiValue, AbiVersion, DatacodeError, DatacodeModule, DatacodeModuleLegacy, VmContext,
};

fn header_path() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../include/datacode.h");
    p.is_file().then_some(p)
}

fn compiler_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn enum_field_offset<T, U>(base: &T, field: &U) -> usize {
    field as *const U as usize - base as *const T as usize
}

fn rust_layout() -> HashMap<String, usize> {
    let mut m = HashMap::new();

    m.insert("abi_version.size".into(), size_of::<AbiVersion>());
    m.insert("error.size".into(), size_of::<DatacodeError>());
    m.insert("value.size".into(), size_of::<AbiValue>());
    m.insert("value.align".into(), std::mem::align_of::<AbiValue>());
    m.insert("export.size".into(), size_of::<AbiExport>());
    m.insert("export_table.size".into(), size_of::<AbiExportTable>());
    m.insert("class.size".into(), size_of::<AbiClassDescriptor>());
    m.insert("global.size".into(), size_of::<AbiGlobalDescriptor>());
    m.insert(
        "native_param_meta.size".into(),
        size_of::<AbiNativeParamMeta>(),
    );
    m.insert(
        "plugin_hooks.size".into(),
        size_of::<AbiPluginHooksDescriptor>(),
    );
    m.insert(
        "opaque_type.size".into(),
        size_of::<AbiOpaqueTypeDescriptor>(),
    );
    m.insert("desc_v4.size".into(), size_of::<AbiModuleDescriptorV4>());
    m.insert("desc.size".into(), size_of::<AbiModuleDescriptor>());
    m.insert(
        "module_legacy.size".into(),
        size_of::<DatacodeModuleLegacy>(),
    );
    m.insert("module.size".into(), size_of::<DatacodeModule>());
    m.insert("vm_context.size".into(), size_of::<VmContext>());

    m.insert("export.name".into(), offset_of!(AbiExport, name));
    m.insert("export.func".into(), offset_of!(AbiExport, func));
    m.insert("export.arity".into(), offset_of!(AbiExport, arity));
    m.insert("export.flags".into(), offset_of!(AbiExport, flags));

    m.insert(
        "module.abi_version".into(),
        offset_of!(DatacodeModule, abi_version),
    );
    m.insert("module.name".into(), offset_of!(DatacodeModule, name));
    m.insert(
        "module.export_table".into(),
        offset_of!(DatacodeModule, export_table),
    );
    m.insert(
        "module.register".into(),
        offset_of!(DatacodeModule, register),
    );

    m.insert(
        "desc.native_param_metas".into(),
        offset_of!(AbiModuleDescriptor, native_param_metas),
    );
    m.insert(
        "desc.plugin_hooks".into(),
        offset_of!(AbiModuleDescriptor, plugin_hooks),
    );
    m.insert(
        "desc.opaque_types".into(),
        offset_of!(AbiModuleDescriptor, opaque_types),
    );

    m.insert("vm.alloc".into(), offset_of!(VmContext, alloc));
    m.insert("vm.throw_error".into(), offset_of!(VmContext, throw_error));
    m.insert(
        "vm.register_native".into(),
        offset_of!(VmContext, register_native),
    );
    m.insert(
        "vm.check_permission".into(),
        offset_of!(VmContext, check_permission),
    );
    m.insert(
        "vm.resolve_write_path".into(),
        offset_of!(VmContext, resolve_write_path),
    );
    m.insert("vm.to_json".into(), offset_of!(VmContext, to_json));

    let int = AbiValue::Int(1);
    match &int {
        AbiValue::Int(v) => {
            m.insert("value.u".into(), enum_field_offset(&int, v));
        }
        _ => unreachable!(),
    }
    let array = AbiValue::Array(std::ptr::null_mut(), 0);
    match &array {
        AbiValue::Array(ptr, len) => {
            m.insert("value.array.ptr".into(), enum_field_offset(&array, ptr));
            m.insert("value.array.len".into(), enum_field_offset(&array, len));
        }
        _ => unreachable!(),
    }
    let table = AbiValue::Table {
        headers: std::ptr::null_mut(),
        headers_len: 0,
        cells: std::ptr::null_mut(),
        rows: 0,
        cols: 0,
    };
    match &table {
        AbiValue::Table {
            headers,
            headers_len,
            cells,
            rows,
            cols,
        } => {
            m.insert(
                "value.table.headers".into(),
                enum_field_offset(&table, headers),
            );
            m.insert(
                "value.table.headers_len".into(),
                enum_field_offset(&table, headers_len),
            );
            m.insert("value.table.cells".into(), enum_field_offset(&table, cells));
            m.insert("value.table.rows".into(), enum_field_offset(&table, rows));
            m.insert("value.table.cols".into(), enum_field_offset(&table, cols));
        }
        _ => unreachable!(),
    }
    let opaque = AbiValue::PluginOpaque { tag: 0, id: 0 };
    match &opaque {
        AbiValue::PluginOpaque { tag, id } => {
            m.insert("value.opaque.tag".into(), enum_field_offset(&opaque, tag));
            m.insert("value.opaque.id".into(), enum_field_offset(&opaque, id));
        }
        _ => unreachable!(),
    }

    m
}

const C_PROGRAM: &str = r#"
#include <stdio.h>
#include <stddef.h>
#include "datacode.h"

#ifdef __cplusplus
#define DC_ALIGNOF(T) alignof(T)
#else
#define DC_ALIGNOF(T) _Alignof(T)
#endif

#define P(name, expr) printf("%s=%zu\n", name, (size_t)(expr))

int main(void) {
    P("abi_version.size", sizeof(DatacodeAbiVersion));
    P("error.size", sizeof(DatacodeError));
    P("value.size", sizeof(DatacodeValue));
    P("value.align", DC_ALIGNOF(DatacodeValue));
    P("export.size", sizeof(DatacodeAbiExport));
    P("export_table.size", sizeof(DatacodeAbiExportTable));
    P("class.size", sizeof(DatacodeAbiClassDescriptor));
    P("global.size", sizeof(DatacodeAbiGlobalDescriptor));
    P("native_param_meta.size", sizeof(DatacodeAbiNativeParamMeta));
    P("plugin_hooks.size", sizeof(DatacodeAbiPluginHooksDescriptor));
    P("opaque_type.size", sizeof(DatacodeAbiOpaqueTypeDescriptor));
    P("desc_v4.size", sizeof(DatacodeAbiModuleDescriptorV4));
    P("desc.size", sizeof(DatacodeAbiModuleDescriptor));
    P("module_legacy.size", sizeof(DatacodeModuleLegacy));
    P("module.size", sizeof(DatacodeModule));
    P("vm_context.size", sizeof(DatacodeVmContext));

    P("export.name", offsetof(DatacodeAbiExport, name));
    P("export.func", offsetof(DatacodeAbiExport, func));
    P("export.arity", offsetof(DatacodeAbiExport, arity));
    P("export.flags", offsetof(DatacodeAbiExport, flags));

    P("module.abi_version", offsetof(DatacodeModule, abi_version));
    P("module.name", offsetof(DatacodeModule, name));
    P("module.export_table", offsetof(DatacodeModule, export_table));
    P("module.register", offsetof(DatacodeModule, register_fn));

    P("desc.native_param_metas", offsetof(DatacodeAbiModuleDescriptor, native_param_metas));
    P("desc.plugin_hooks", offsetof(DatacodeAbiModuleDescriptor, plugin_hooks));
    P("desc.opaque_types", offsetof(DatacodeAbiModuleDescriptor, opaque_types));

    P("vm.alloc", offsetof(DatacodeVmContext, alloc));
    P("vm.throw_error", offsetof(DatacodeVmContext, throw_error));
    P("vm.register_native", offsetof(DatacodeVmContext, register_native));
    P("vm.check_permission", offsetof(DatacodeVmContext, check_permission));
    P("vm.resolve_write_path", offsetof(DatacodeVmContext, resolve_write_path));
    P("vm.to_json", offsetof(DatacodeVmContext, to_json));

    P("value.u", offsetof(DatacodeValue, u));
    P("value.array.ptr", offsetof(DatacodeValue, u.array_val.ptr));
    P("value.array.len", offsetof(DatacodeValue, u.array_val.len));
    P("value.table.headers", offsetof(DatacodeValue, u.table_val.headers));
    P("value.table.headers_len", offsetof(DatacodeValue, u.table_val.headers_len));
    P("value.table.cells", offsetof(DatacodeValue, u.table_val.cells));
    P("value.table.rows", offsetof(DatacodeValue, u.table_val.rows));
    P("value.table.cols", offsetof(DatacodeValue, u.table_val.cols));
    P("value.opaque.tag", offsetof(DatacodeValue, u.plugin_opaque_val.tag));
    P("value.opaque.id", offsetof(DatacodeValue, u.plugin_opaque_val.id));
    return 0;
}
"#;

#[test]
fn c_header_matches_rust_layout() {
    let Some(header) = header_path() else {
        eprintln!("skipping C header layout test: include/datacode.h not found");
        return;
    };
    if !compiler_available("cc") {
        eprintln!("skipping C header layout test: no `cc` compiler on PATH");
        return;
    }

    let include_dir = header.parent().expect("header has a parent");
    let unique = format!(
        "datacode_abi_header_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = std::env::temp_dir().join(unique);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let c_path = dir.join("layout_check.c");
    let exe_path = dir.join("layout_check");
    std::fs::write(&c_path, C_PROGRAM).expect("write C probe");

    let output = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(include_dir)
        .arg(&c_path)
        .arg("-o")
        .arg(&exe_path)
        .output()
        .expect("run cc");

    assert!(
        output.status.success(),
        "C header failed to compile:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let run = Command::new(&exe_path).output().expect("run layout probe");
    assert!(
        run.status.success(),
        "C layout probe failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );

    let stdout = String::from_utf8(run.stdout).expect("probe output is UTF-8");
    let mut c_layout = HashMap::new();
    for line in stdout.lines() {
        let (key, value) = line.split_once('=').expect("key=value output");
        c_layout.insert(
            key.to_owned(),
            value.parse::<usize>().expect("numeric layout value"),
        );
    }

    let rust = rust_layout();
    let mut failures = Vec::new();
    for (key, expected) in &rust {
        match c_layout.get(key) {
            Some(actual) if actual == expected => {}
            Some(actual) => failures.push(format!("{key}: C={actual} Rust={expected}")),
            None => failures.push(format!("{key}: missing from C output")),
        }
    }
    assert!(
        failures.is_empty(),
        "C header / Rust ABI layout mismatch:\n{}",
        failures.join("\n")
    );

    // C++ compatibility: the header must compile as C++ too (no `register` field
    // name, no C-only constructs).
    if compiler_available("c++") {
        let cxx = Command::new("c++")
            .args([
                "-x",
                "c++",
                "-std=c++17",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-I",
            ])
            .arg(include_dir)
            .arg("-fsyntax-only")
            .arg(&c_path)
            .output()
            .expect("run c++");
        assert!(
            cxx.status.success(),
            "C header failed C++ syntax check:\n{}",
            String::from_utf8_lossy(&cxx.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}
