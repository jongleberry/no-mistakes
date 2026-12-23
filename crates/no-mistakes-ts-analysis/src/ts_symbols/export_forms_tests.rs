use super::*;

/// The form of each export: the import it forwards, `tool`, or `own`.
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
                Some(ExportForm::ToolKey) => "tool".to_string(),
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
fn settings_and_migration_names_belong_to_the_tool() {
    assert_forms(
        "const a = require('./a');\nmodule.exports = { mode: 'x', run() {}, a, b: require('./b') };\n",
        &[("mode", "tool"), ("run", "tool"), ("a", "./a#*"), ("b", "own")],
    );
    assert_forms(
        "module.exports = { up() {}, down: () => {}, seed() {} };\n",
        &[("up", "tool"), ("down", "tool"), ("seed", "own")],
    );
    assert_forms("exports.up = () => {};\n", &[("up", "own")]);
}
