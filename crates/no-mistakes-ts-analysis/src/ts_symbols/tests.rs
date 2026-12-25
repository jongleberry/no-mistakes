use super::*;

fn syms(src: &str) -> FileSymbols {
    extract_symbols(src, false).unwrap()
}

fn syms_tsx(src: &str) -> FileSymbols {
    extract_symbols(src, true).unwrap()
}

// ── Imports ──────────────────────────────────────────────────────────────

#[test]
fn named_import() {
    let s = syms("import { foo } from './foo.mts';");
    assert_eq!(s.imports.len(), 1);
    assert_eq!(s.imports[0].imported, "foo");
    assert_eq!(s.imports[0].local, "foo");
    assert_eq!(s.imports[0].source, "./foo.mts");
    assert!(!s.imports[0].is_type_only);
}

#[test]
fn named_import_aliased() {
    let s = syms("import { foo as bar } from './foo.mts';");
    assert_eq!(s.imports[0].imported, "foo");
    assert_eq!(s.imports[0].local, "bar");
}

#[test]
fn type_only_import() {
    let s = syms("import type { Foo } from './types.mts';");
    assert_eq!(s.imports[0].imported, "Foo");
    assert!(s.imports[0].is_type_only);
}

#[test]
fn namespace_import() {
    let s = syms("import * as ns from './utils.mts';");
    assert_eq!(s.imports[0].imported, "*");
    assert_eq!(s.imports[0].local, "ns");
}

#[test]
fn default_import() {
    let s = syms("import app from './app.mts';");
    assert_eq!(s.imports[0].imported, "default");
    assert_eq!(s.imports[0].local, "app");
}

#[test]
fn multiple_named_imports() {
    let s = syms("import { a, b, c } from './mod.mts';");
    assert_eq!(s.imports.len(), 3);
    let names: Vec<_> = s.imports.iter().map(|i| i.imported.as_str()).collect();
    assert!(names.contains(&"a"));
    assert!(names.contains(&"b"));
    assert!(names.contains(&"c"));
}

#[test]
fn side_effect_import_has_no_symbols() {
    let s = syms("import './setup.mts';");
    assert!(s.imports.is_empty());
}

#[test]
fn panicked_parse_returns_error() {
    let err = extract_symbols("export const = ;", false).unwrap_err();
    assert!(format!("{err:#}").contains(":1:14: syntax error: "));
}

// ── Exports — functions and classes ──────────────────────────────────────

#[test]
fn export_function() {
    let s = syms("export function greet() {}");
    assert_eq!(s.exports.len(), 1);
    assert_eq!(s.exports[0].name, "greet");
    assert_eq!(s.exports[0].kind, ExportKind::Function);
}

#[test]
fn export_class() {
    let s = syms("export class Foo {}");
    assert_eq!(s.exports[0].kind, ExportKind::Class);
    assert_eq!(s.exports[0].name, "Foo");
}

#[test]
fn export_const() {
    let s = syms("export const x = 1;");
    assert_eq!(s.exports[0].kind, ExportKind::Const);
    assert_eq!(s.exports[0].name, "x");
}

#[test]
fn export_let() {
    let s = syms("export let y = 2;");
    assert_eq!(s.exports[0].kind, ExportKind::Let);
}

#[test]
fn export_var() {
    let s = syms("export var z = 3;");
    assert_eq!(s.exports[0].kind, ExportKind::Var);
}

#[test]
fn export_namespace_declaration_emits_const_symbol() {
    let s = syms("export namespace Internal { export const value = 1; }");
    assert_eq!(s.exports.len(), 1);
    assert_eq!(s.exports[0].name, "Internal");
    assert_eq!(s.exports[0].kind, ExportKind::Const);
    assert!(!s.exports[0].is_type_only);
}

#[test]
fn unnamed_inline_exports_are_ignored() {
    let mut out = FileSymbols::default();
    push_export_if_named(&mut out, None, ExportKind::Function, 1, false);
    assert!(out.exports.is_empty());
}

// ── Exports — type-level ─────────────────────────────────────────────────

#[test]
fn export_type_alias() {
    let s = syms("export type MyType = string;");
    assert_eq!(s.exports[0].kind, ExportKind::TypeAlias);
    assert_eq!(s.exports[0].name, "MyType");
    assert!(s.exports[0].is_type_only);
}

#[test]
fn export_interface() {
    let s = syms("export interface IFoo { x: number; }");
    assert_eq!(s.exports[0].kind, ExportKind::Interface);
    assert_eq!(s.exports[0].name, "IFoo");
    assert!(s.exports[0].is_type_only);
}

#[test]
fn export_enum() {
    let s = syms("export enum Color { Red, Green }");
    assert_eq!(s.exports[0].kind, ExportKind::Enum);
    assert_eq!(s.exports[0].name, "Color");
    assert!(!s.exports[0].is_type_only);
}

// ── Exports — default ───────────────────────────────────────────────────

#[test]
fn export_default_function() {
    let s = syms("export default function handler() {}");
    assert_eq!(s.exports[0].kind, ExportKind::Default);
    assert_eq!(s.exports[0].name, "handler");
}

#[test]
fn export_default_anonymous() {
    let s = syms("export default 42;");
    assert_eq!(s.exports[0].kind, ExportKind::Default);
    assert_eq!(s.exports[0].name, "default");
}

#[test]
fn export_default_class_interface_and_identifier_names() {
    let s = syms(
        r#"
const value = 1;
export default value;
"#,
    );
    assert_eq!(s.exports[0].name, "value");

    let class_symbols = syms("export default class NamedDefault {}");
    assert_eq!(class_symbols.exports[0].name, "NamedDefault");

    let anonymous_class = syms("export default class {}");
    assert_eq!(anonymous_class.exports[0].name, "default");

    let interface_symbols = syms("export default interface DefaultShape {}");
    assert_eq!(interface_symbols.exports[0].name, "DefaultShape");
    assert!(interface_symbols.exports[0].is_type_only);
}

// ── Exports — re-exports ─────────────────────────────────────────────────

#[test]
fn export_named_reexport() {
    let s = syms("export { foo } from './foo.mts';");
    assert_eq!(s.exports.len(), 1);
    match &s.exports[0].kind {
        ExportKind::ReExport { source, imported } => {
            assert_eq!(source, "./foo.mts");
            assert_eq!(imported, "foo");
        }
        _ => panic!("expected ReExport"),
    }
}

#[test]
fn export_type_reexport_forms_are_type_only() {
    let s = syms(
        r#"
export type { Foo } from './foo.mts';
export { type Bar } from './bar.mts';
export type * from './types.mts';
"#,
    );
    assert_eq!(s.exports.len(), 3);
    assert!(s.exports.iter().all(|export| export.is_type_only));
}

#[test]
fn local_type_specifier_exports_are_type_only() {
    let s = syms(
        r#"
type Public = string;
interface Shape {}
export { Public, Shape };
"#,
    );
    assert_eq!(s.exports.len(), 2);
    assert!(s.exports.iter().all(|export| export.is_type_only));
}

#[test]
fn local_type_and_value_specifier_exports_both_sides() {
    let s = syms(
        r#"
import { Imported } from './mod';
interface Field { label: string }
function Field() {}
type Item = { id: string };
const Item = 1;
interface Widget {}
class Widget {}
type Mode = 'a';
enum Mode { A }
interface Destructured {}
const { Destructured } = source;
type Imported = string;
export { Field, Item, Widget, Mode, Destructured, Imported as Renamed };
"#,
    );
    let sides: Vec<_> = s
        .exports
        .iter()
        .map(|export| (export.name.as_str(), &export.kind, export.is_type_only))
        .collect();
    let expected = [
        ("Field", ExportKind::Interface),
        ("Item", ExportKind::TypeAlias),
        ("Widget", ExportKind::Interface),
        ("Mode", ExportKind::TypeAlias),
        ("Destructured", ExportKind::Interface),
        ("Renamed", ExportKind::TypeAlias),
    ];
    let expected: Vec<_> = expected
        .iter()
        .flat_map(|(name, kind)| [(*name, &ExportKind::Const, false), (*name, kind, true)])
        .collect();
    assert_eq!(sides, expected);
    for renamed in &s.exports[10..] {
        assert_eq!(renamed.local.as_deref(), Some("Imported"));
    }
}

#[test]
fn explicit_type_export_stays_type_only_with_same_named_value() {
    let s = syms(
        r#"
interface Hint { text: string }
function Hint() {}
export type { Hint };
export { type Hint as HintType };
import type { Imported } from './mod';
interface Imported {}
export { Imported };
"#,
    );
    assert_eq!(s.exports.len(), 3);
    assert!(
        s.exports.iter().all(|export| export.is_type_only),
        "expected type-only exports, got {:?}",
        s.exports
    );
}

#[test]
fn export_renamed_reexport() {
    let s = syms("export { foo as bar } from './foo.mts';");
    assert_eq!(s.exports[0].name, "bar");
    match &s.exports[0].kind {
        ExportKind::ReExport { imported, .. } => assert_eq!(imported, "foo"),
        _ => panic!("expected ReExport"),
    }
}

#[test]
fn export_star_reexport() {
    let s = syms("export * from './module.mts';");
    assert_eq!(s.exports[0].name, "*");
    match &s.exports[0].kind {
        ExportKind::ReExport { source, imported } => {
            assert_eq!(source, "./module.mts");
            assert_eq!(imported, "*");
        }
        _ => panic!("expected star ReExport"),
    }
}

#[test]
fn export_namespace_reexport_preserves_exported_name() {
    let s = syms("export * as Namespace from './module.mts';");
    assert_eq!(s.exports[0].name, "Namespace");
    match &s.exports[0].kind {
        ExportKind::ReExport { source, imported } => {
            assert_eq!(source, "./module.mts");
            assert_eq!(imported, "*");
        }
        _ => panic!("expected namespace ReExport"),
    }
}

// ── Multiple and mixed ───────────────────────────────────────────────────

#[test]
fn multiple_exports() {
    let s = syms("export function a() {}\nexport const b = 1;");
    assert_eq!(s.exports.len(), 2);
}

#[test]
fn export_destructuring_and_local_specifiers() {
    let s = syms(
        r#"
const local = 1;
export const { a, b: renamed, ...rest } = source;
export let [first, second = fallback, ...others] = values;
export { local as publicLocal };
"#,
    );
    let names: Vec<_> = s
        .exports
        .iter()
        .map(|export| export.name.as_str())
        .collect();
    for expected in [
        "a",
        "renamed",
        "rest",
        "first",
        "second",
        "others",
        "publicLocal",
    ] {
        assert!(names.contains(&expected), "missing export {expected}");
    }
    let public_local = s
        .exports
        .iter()
        .find(|export| export.name == "publicLocal")
        .unwrap();
    assert_eq!(public_local.local.as_deref(), Some("local"));
}

#[test]
fn export_import_namespace_alias() {
    let s = syms(
        r#"
namespace N {
    export const B = 1;
    export type T = string;
}
export import A = N.B;
export import type TA = N.T;
import Local = N.B;
"#,
    );
    let value_alias = s.exports.iter().find(|e| e.name == "A").unwrap();
    assert!(!value_alias.is_type_only);
    assert!(!value_alias.is_require);
    let type_alias = s.exports.iter().find(|e| e.name == "TA").unwrap();
    assert!(type_alias.is_type_only);
    assert!(!s.exports.iter().any(|e| e.name == "Local"));
}

#[test]
fn mixed_imports_and_exports() {
    let src = r#"
import { x } from './x.mts';
export function use() { return x; }
"#;
    let s = syms(src);
    assert_eq!(s.imports.len(), 1);
    assert_eq!(s.exports.len(), 1);
}

#[test]
fn empty_source() {
    let s = syms("");
    assert!(s.exports.is_empty());
    assert!(s.imports.is_empty());
}

#[test]
fn tsx_extracts_correctly() {
    let src = r#"
import React from 'react';
export function Component() { return null; }
"#;
    let s = syms_tsx(src);
    assert_eq!(s.imports.len(), 1);
    assert_eq!(s.imports[0].imported, "default");
    assert_eq!(s.exports[0].name, "Component");
}

// ── Line numbers ─────────────────────────────────────────────────────────

#[test]
fn export_line_number() {
    let src = "// comment\nexport function foo() {}";
    let s = syms(src);
    assert_eq!(s.exports[0].line, 2);
}

#[test]
fn import_line_number() {
    let src = "// line 1\nimport { x } from './x.mts';";
    let s = syms(src);
    assert_eq!(s.imports[0].line, 2);
}

fn is_pure(src: &str) -> bool {
    let allocator = oxc_allocator::Allocator::default();
    let ret = no_mistakes_ts_facts::ast::parse(
        std::path::Path::new("barrel.mts"),
        &allocator,
        src,
        oxc_span::SourceType::ts(),
    );
    assert!(!ret.fatal_error);
    is_pure_reexport_program(&ret.program)
}

#[test]
fn pure_reexport_module_classification() {
    assert!(is_pure(
        "export { ordersApi } from './orders';\nexport * from './star';"
    ));
    assert!(is_pure(
        "import { refresh } from './refresh';\nexport { refresh };"
    ));
    assert!(is_pure("import foo from './foo';\nexport default foo;"));
    assert!(is_pure(
        "import type { T } from './types';\nexport { ordersApi } from './orders';"
    ));
    assert!(is_pure("import { type T, a } from './a';\nexport { a };"));
    assert!(is_pure("import * as ns from './ns';\nexport { ns };"));

    // Non-pure cases: side-effect imports, top-level code, local declarations, un-reexported imports, empty.
    assert!(!is_pure(""));
    assert!(!is_pure("export {};"));
    assert!(!is_pure(
        "import './side-effect';\nexport { a } from './a';"
    ));
    assert!(!is_pure(
        "import {} from './side-effect';\nexport { a } from './a';"
    ));
    assert!(!is_pure(
        "import { refresh } from './refresh';\nimport { run } from './runner';\nconst dir = '.';\nif (dir) { run(); }\nexport { refresh };"
    ));
    assert!(!is_pure(
        "import { refresh } from './refresh';\nimport { run } from './runner';\nexport { refresh };"
    ));
    assert!(!is_pure("export const x = 1;\nexport { a } from './a';"));
    assert!(!is_pure(
        "export default function() {}\nexport { a } from './a';"
    ));
}
