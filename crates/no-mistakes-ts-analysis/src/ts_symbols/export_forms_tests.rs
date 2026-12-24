use super::*;

/// The form of each export: the import it forwards, `data`, or `own`.
fn forms(source: &str) -> Vec<(String, String)> {
    let symbols = extract_symbols(source, false).unwrap();
    symbols
        .exports
        .iter()
        .enumerate()
        .map(|(index, export)| {
            let form = match symbols.export_forms.get(&index) {
                Some(ExportForm::Import(import)) => {
                    let import = &symbols.imports[*import];
                    format!("{}#{}", import.source, import.imported)
                }
                Some(ExportForm::ImportMember(import, name)) => {
                    format!("{}.{name}", symbols.imports[*import].source)
                }
                Some(ExportForm::InlineData) => "data".to_string(),
                None => "own".to_string(),
            };
            (export.name.clone(), form)
        })
        .collect()
}

fn assert_forms(source: &str, expected: &[(&str, &str)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|(name, form)| (name.to_string(), form.to_string()))
        .collect();
    assert_eq!(forms(source), expected, "{source}");
}

#[test]
fn module_exports_forward_unchanged_import_bindings() {
    assert_forms(
        r#"
import create, { a, b as c, type T } from "./m";
import * as ns from "./ns";
import type { Status, Kind } from "./types";
import eq = require("./eq");
const Status = {};
enum Kind {}
const own = a;
export { a, c as b, ns, eq, own, Status, Kind, create as make };
export type { T };
export default create;
"#,
        &[
            ("a", "./m#a"),
            ("b", "./m#b"),
            ("ns", "./ns#*"),
            ("eq", "./eq#*"),
            ("own", "own"),
            ("Status", "own"),
            ("Kind", "own"),
            ("make", "./m#default"),
            ("T", "./m#T"),
            ("create", "./m#default"),
        ],
    );
}

#[test]
fn an_exported_import_equals_binding_is_forwarded_under_another_name() {
    assert_forms(
        "export import eq = require(\"./eq\");\nexport { eq as legacy };\n",
        &[("eq", "own"), ("legacy", "./eq#*")],
    );
}

#[test]
fn commonjs_exports_forward_only_bindings_that_hold_the_required_value() {
    assert_forms(
        r#"
const { a, b: renamed, c = 1, ...rest } = require("./m");
var kept = require("./kept");
let next = require("./next");
var twice = require("./first");
var twice = require("./second");
next++;
exports.stub = void 0;
exports.stub = a;
module.exports.b = renamed;
exports.c = c;
exports.rest = rest;
exports.kept = kept;
exports.next = next;
exports.twice = twice;
exports.again = a;
exports.again = kept;
"#,
        &[
            ("stub", "./m#a"),
            ("b", "./m#b"),
            ("c", "own"),
            ("rest", "own"),
            ("kept", "./kept#*"),
            ("next", "own"),
            ("twice", "own"),
            ("again", "own"),
        ],
    );
}

#[test]
fn a_member_of_a_required_module_is_forwarded() {
    assert_forms(
        r#"
const lib = require("./lib");
const { nested, ...rest } = require("./nested");
let next = require("./next");
next = {};
module.exports = {
  a: lib.a, renamed: lib.b, called: lib.c(), deep: lib.d.e, computed: lib["f"],
  nested: nested.g, rest: rest.h, next: next.i, own: local.j,
};
"#,
        &[
            ("a", "./lib.a"),
            ("renamed", "./lib.b"),
            ("called", "own"),
            ("deep", "own"),
            ("computed", "own"),
            ("nested", "own"),
            ("rest", "own"),
            ("next", "own"),
            ("own", "own"),
        ],
    );
}

#[test]
fn a_replaced_member_of_a_required_module_is_not_forwarded() {
    let write = |write: &str| -> Vec<String> {
        let source = format!(
            "const lib = require(\"./lib\");\n{write};\nexports.a = lib.a;\nexports.b = lib.b;\n"
        );
        forms(&source).into_iter().map(|(_, form)| form).collect()
    };
    let only_b: Vec<String> = vec!["own".into(), "./lib.b".into()];
    let none: Vec<String> = vec!["own".into(), "own".into()];
    let both: Vec<String> = vec!["./lib.a".into(), "./lib.b".into()];
    for (statement, expected) in [
        ("lib.a = wrap(lib.a)", &only_b),
        ("lib[\"a\"] = wrap(lib.a)", &only_b),
        ("({ a: lib.a } = other)", &only_b),
        ("function init() { lib.a ??= fallback; }", &only_b),
        ("Object.assign(lib, { a, c() {} })", &only_b),
        ("lib[name] = wrap(lib[name])", &none),
        ("Object.assign(lib, overrides)", &none),
        ("Object.assign(lib, { ...overrides })", &none),
        ("lib.c = lib.a", &both),
        ("other.a = lib.a", &both),
        ("Object.assign({}, lib)", &both),
        ("getLib().a = lib.a", &both),
    ] {
        assert_eq!(&write(statement), expected, "{statement}");
    }
}

#[test]
fn only_object_keys_with_written_out_values_are_inline_data() {
    assert_forms(
        r#"
module.exports = {
  text: "x", count: -1, on: true, none: null, big: 1n, pattern: /x/, line: `a`, joined: `a${1}`, built: `a${b}`,
  list: ["a", { b: 1 }], nested: { a: [] },
  run() {}, arrow: () => 1, url: process.env.URL, made: create(),
  plugins: [create()], methods: { run() {} }, spread: { ...base }, items: [...base],
};
"#,
        &[
            ("text", "data"),
            ("count", "data"),
            ("on", "data"),
            ("none", "data"),
            ("big", "data"),
            ("pattern", "data"),
            ("line", "data"),
            ("joined", "data"),
            ("built", "own"),
            ("list", "data"),
            ("nested", "data"),
            ("run", "own"),
            ("arrow", "own"),
            ("url", "own"),
            ("made", "own"),
            ("plugins", "own"),
            ("methods", "own"),
            ("spread", "own"),
            ("items", "own"),
        ],
    );
    assert_forms("exports.LIMIT = 10;\n", &[("LIMIT", "own")]);
}

#[test]
fn a_key_that_can_be_written_again_is_not_inline_data() {
    assert_forms(
        "module.exports = { a: 1, ...rest, b: 2 };\n",
        &[("a", "own"), ("b", "data")],
    );
    assert_forms("module.exports = { a: 1, a: () => 2 };\n", &[("a", "own")]);
    assert_forms(
        "module.exports = { a: 1 };\nObject.assign(module.exports, rest);\n",
        &[("a", "own")],
    );
}
