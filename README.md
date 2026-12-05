# Datacode-abi

`no_std`, dependency-free, **`#![forbid(unsafe_code)]`** crate that defines the
C-compatible contract between the DataCode VM and native modules. It is the
**single source of truth** for the FFI layout.

## What it contains

- `AbiValue` (`Value`) — the value type on the VM ↔ module boundary.
- `AbiVersion`, `DATACODE_ABI_VERSION`, `abi_compatible`,
  `check_compatibility`.
- Module descriptors and export tables (functions, classes, globals, native
  parameter metadata, plugin hooks, opaque types).
- `VmContext` and `NativeAbiFn`.
- `DatacodeError`.

The VM-side bridge between internal values and `AbiValue` lives in the runtime,
not here.

## Dependency

```toml
datacode_abi = { path = "datacode_sdk/datacode_abi" }
```

For Rust modules use **`datacode_sdk`**, which re-exports this crate as
`datacode_sdk::abi` and adds macros, `Args`, panic containment, and
`ModuleBuilder`.

## Version

`AbiVersion` is `{ major: u16, minor: u16 }`.

Current contract: `DATACODE_ABI_VERSION` = **1.15**
(`DATACODE_ABI_MAJOR = 1`, `DATACODE_ABI_MINOR = 15`).

Compatibility (`abi_compatible(module, vm)`):

- same `major`;
- `module.minor <= vm.minor`.

Bump **minor** for additive changes; bump **major** for incompatible layout or
semantic changes.

### Forward-compatibility caveat

Additive `AbiValue` variants are safe only if the runtime never passes a variant
to a module built for an older minor. An older Rust module has no discriminant
for a newer variant, and observing an unknown discriminant is undefined
behaviour. Loaders that accept `module.minor < vm.minor` must gate values using
`AbiValue::abi_minor()` / `AbiValue::is_supported_by(module_minor)`.

### Minor milestones

| Minor | Added |
|---|---|
| 2 | root `AbiModuleDescriptor`, `datacode_module_entry`, class/global tables |
| 3 | `Value::PluginOpaque { tag, id }` |
| 4 | `Value::Table` |
| 5 | descriptor trailing fields: native param metadata, plugin hooks, opaque types |
| 6 | `Value::Bytes` |
| 8 | `Value::Date` |
| 9 | `Value::Duration` |
| 10 | `VmContext::check_permission` |
| 11 | `Value::Json` |
| 12 | `VmContext::resolve_write_path` |
| 13 | `VmContext::to_json` |
| 14 | `AbiPluginHooksDescriptor::cleanup` |
| 15 | richer `DatacodeError` variants (`ValueError`, `IOError`, `KeyError`, `PermissionError`) |

## Entry points

| Symbol | Type | Purpose |
|---|---|---|
| **`datacode_module_entry`** (`DATACODE_MODULE_ENTRY_SYMBOL`) | `DatacodeModuleEntryFn` → `*const AbiModuleDescriptor` | Preferred: one root descriptor, no `register` callback |
| **`datacode_module`** (`DATACODE_MODULE_SYMBOL`) | `DatacodeModuleFn` → `*const DatacodeModule` | Transitional/legacy wrapper |

The VM checks `abi_version` before reading any table.

## Loading modes (`DatacodeModule`)

After the ABI check the VM branches on `minor`:

- **`minor == 0`** — `DatacodeModuleLegacy` (three fields: `abi_version`,
  `name`, `register`). Exports are collected by calling `register` with a
  capturing `VmContext`.
- **`minor >= 1`** — `DatacodeModule`:
  - non-null `export_table` → exports are read **only** from
    `AbiExportTable` / `AbiExport`; `register` is not called;
  - null `export_table` + `register` → callback registration;
  - both absent → load fails.

`AbiModuleDescriptor` (via `datacode_module_entry`) describes flat functions,
classes with methods, and module-level globals. ABI 1.5+ appends native
parameter metadata, plugin hook names, and opaque type tables. A module with
`minor < 5` must be read through the `AbiModuleDescriptorV4` prefix only.

## Values

`AbiValue` is a `#[repr(C)]` enum. Its C ABI is a C enum tag followed by a union
of payloads. On 64-bit targets the tag is 4 bytes, the payload starts at offset
8, and the value is 48 bytes.

Variants (since ABI minor):

| Variant | Since |
|---|---|
| `Int`, `Float`, `Bool`, `Str`, `Null`, `Array`, `Object` | 1.0 |
| `PluginOpaque { tag, id }` | 1.3 |
| `Table { headers, headers_len, cells, rows, cols }` | 1.4 |
| `Bytes { ptr, len }` | 1.6 |
| `Date { secs, nanos, offset_secs }` | 1.8 |
| `Duration { secs, nanos }` | 1.9 |
| `Json(*const c_char)` | 1.11 |

Pointers are valid for one native call and are read-only. The module must copy
anything it needs to keep and must never free VM-owned memory.

Signature:

```text
NativeAbiFn = extern "C" fn(*mut VmContext, *const AbiValue, argc) -> AbiValue
```

`args` may be null when `argc == 0`.

## VmContext

Fields (ABI minor in parentheses):

- `alloc` — allocate through the VM allocator;
- `throw_error(code, msg)` — report a `DatacodeError`;
- `register_native(ctx, name, func)` — callback registration;
- `check_permission(key)` (1.10+);
- `resolve_write_path(path)` (1.12+);
- `to_json(value)` (1.13+).

Pointers returned by `resolve_write_path` / `to_json` are valid until the next
VM call on the same thread; copy them immediately.

## Errors

`DatacodeError` is `#[repr(C)]`: `Ok`, `TypeError`, `RuntimeError`, `Panic`,
`ValueError`, `IOError`, `KeyError`, `PermissionError`.

## Thread safety

Descriptor structs are plain data tables containing raw pointers. They are
intentionally **not** `Send`/`Sync`. Sharing them across threads requires the
pointed-to data to be immutable and process-lifetime (the SDK macros guarantee
this by leaking `'static` tables). The crate itself contains no unsafe code and
no thread-local state.

## C header

`include/datacode.h` in the SDK repository mirrors this layout for ABI 1.15.
`datacode_abi/tests/c_header_layout.rs` compiles a C probe against it and
compares every size/offset with Rust, including a C++ syntax check.

## License

MIT.
