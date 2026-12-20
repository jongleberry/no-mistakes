use super::*;

fn syms(src: &str) -> FileSymbols {
    extract_symbols(src, false).unwrap()
}

#[test]
fn ts_export_assignment_import_equals_and_overloads() {
    let s = syms(
        r#"
import eq = require("./legacy");
export import pubEq = require("./pub");
export type Foo = string;
export namespace Foo { export const x = 1; }
export namespace Foo { export const y = 2; }
export function ov(a: string): string;
export function ov(a: number): number;
export function ov(a: string | number): string | number { return a; }
export default function def(a: string): string;
export default function def(a: string | number): string | number { return a; }
export = { a: 1, b: 2 };
"#,
    );
    assert!(s
        .imports
        .iter()
        .any(|i| i.source == "./legacy" && i.local == "eq" && i.imported == "*"));
    assert!(s
        .imports
        .iter()
        .any(|i| i.source == "./pub" && i.local == "pubEq" && i.imported == "*"));
    assert!(s.exports.iter().any(|e| {
        e.name == "pubEq"
            && matches!(&e.kind, ExportKind::ReExport { source, imported } if source == "./pub" && imported == "*")
    }));
    // Type Foo + single runtime Foo namespace
    assert_eq!(
        s.exports
            .iter()
            .filter(|e| e.name == "Foo" && e.is_type_only)
            .count(),
        1
    );
    assert_eq!(
        s.exports
            .iter()
            .filter(|e| e.name == "Foo" && !e.is_type_only)
            .count(),
        1
    );
    // Function and default overloads deduplicated
    assert_eq!(s.exports.iter().filter(|e| e.name == "ov").count(), 1);
    assert_eq!(
        s.exports
            .iter()
            .filter(|e| e.kind == ExportKind::Default)
            .count(),
        1
    );
    assert!(s.exports.iter().any(|e| e.name == "a"));
    assert!(s.exports.iter().any(|e| e.name == "b"));

    let assign_ident = syms("const Thing = 1; export = Thing;");
    assert_eq!(assign_ident.exports[0].name, "Thing");
    assert_eq!(assign_ident.exports[0].kind, ExportKind::Default);

    let assign_empty = syms("export = {};");
    assert_eq!(assign_empty.exports[0].name, "default");
    assert_eq!(assign_empty.exports[0].kind, ExportKind::Default);
}

#[test]
fn shadowed_cjs_and_internal_import_equals_emit_nothing() {
    let s = syms(
        r#"
const exports = {};
exports.fake = 1;
const { module } = { module: { exports: {} } };
module.exports = { fake2: 2 };
function require(p: string) { return p; }
const local = require("./nope");
module.exports = require("./also-nope");
exports.re = require("./nope").x;
const [req] = [];
namespace Ns { export const V = 1; }
import Alias = Ns.V;
export function dummy() { return [local, req, Alias]; }
"#,
    );
    assert!(s.imports.is_empty());
    assert_eq!(s.exports.len(), 1);
    assert_eq!(s.exports[0].name, "dummy");

    let shadowed_by_export = syms(
        r#"
export function exports() {}
export class module {}
export const require = (s: string) => s;
exports.nope = 1;
module.exports = 2;
const x = require("./nope");
"#,
    );
    assert!(shadowed_by_export.imports.is_empty());
    assert_eq!(shadowed_by_export.exports.len(), 3);
}
