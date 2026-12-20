use super::*;

fn syms(src: &str) -> FileSymbols {
    extract_symbols(src, false).unwrap()
}

fn export_names(s: &FileSymbols) -> Vec<(&str, &ExportKind, u32)> {
    s.exports
        .iter()
        .map(|e| (e.name.as_str(), &e.kind, e.line))
        .collect()
}

#[test]
fn cjs_require_forms_extract_imports() {
    let s = syms(
        r#"
const whole = require("./whole");
const { alpha, beta: renamed, ...rest } = require(`./destructured`);
const single = require("./single").gamma;
const computed = require("./computed")["delta"];
const withDefault = require("./def");
const { a = 1 } = require("./assign");
const arr = require("./arr");
const [ignored] = require("./arr");
"#,
    );
    let rows: Vec<(&str, &str, &str)> = s
        .imports
        .iter()
        .map(|i| (i.source.as_str(), i.imported.as_str(), i.local.as_str()))
        .collect();
    assert!(rows.contains(&("./whole", "*", "whole")));
    assert!(rows.contains(&("./destructured", "alpha", "alpha")));
    assert!(rows.contains(&("./destructured", "beta", "renamed")));
    assert!(rows.contains(&("./destructured", "*", "rest")));
    assert!(rows.contains(&("./single", "gamma", "single")));
    assert!(rows.contains(&("./computed", "delta", "computed")));
    assert!(rows.contains(&("./def", "*", "withDefault")));
    assert!(rows.contains(&("./assign", "a", "a")));
    assert!(rows.contains(&("./arr", "*", "arr")));
    assert!(!rows.iter().any(|(_, _, local)| *local == "ignored"));
    assert!(s.imports.iter().all(|i| {
        i.is_require && i.import_kind() == no_mistakes_ts_facts::extract::ImportKind::Require
    }));
}

#[test]
fn named_import_kind_distinguishes_esm_type_and_require() {
    let s = syms(
        r#"
import { a } from "./esm";
import type { T } from "./types";
import eq = require("./cjs");
"#,
    );
    let by_local = |local: &str| s.imports.iter().find(|i| i.local == local).unwrap();
    assert!(!by_local("a").is_require);
    assert_eq!(
        by_local("a").import_kind(),
        no_mistakes_ts_facts::extract::ImportKind::Static
    );
    assert!(!by_local("T").is_require);
    assert_eq!(
        by_local("T").import_kind(),
        no_mistakes_ts_facts::extract::ImportKind::Type
    );
    assert!(by_local("eq").is_require);
    assert_eq!(
        by_local("eq").import_kind(),
        no_mistakes_ts_facts::extract::ImportKind::Require
    );
}

#[test]
fn cjs_module_exports_and_named_exports() {
    let s = syms(
        r#"
exports.__esModule = true;
exports.stub = void 0;
exports.loneStub = void 0;
exports.stub = () => 1;
exports.stub = () => 2;
exports.fn = function () {};
exports.Cls = class {};
exports["strKey"] = 42;
module.exports.sub = () => {};
exports.chainedA = exports.chainedB = 7;
exports.re = require("./dep").foo;
exports.reAll = require("./all");
module.exports = {
  __esModule: true,
  used,
  aliased: other,
  method() {},
  reMember: require("./m").x,
  objVal: 1,
};
"#,
    );
    let names = export_names(&s);
    assert!(!names.iter().any(|(n, _, _)| *n == "__esModule"));
    let stub = s.exports.iter().find(|e| e.name == "stub").unwrap();
    assert_eq!(stub.kind, ExportKind::Function);
    assert_eq!(stub.line, 5);
    assert_eq!(s.exports.iter().filter(|e| e.name == "stub").count(), 1);
    assert!(names.iter().any(|(n, _, _)| *n == "loneStub"));
    assert!(names
        .iter()
        .any(|(n, k, _)| *n == "fn" && **k == ExportKind::Function));
    assert!(names
        .iter()
        .any(|(n, k, _)| *n == "Cls" && **k == ExportKind::Class));
    assert!(names.iter().any(|(n, _, _)| *n == "strKey"));
    assert!(names.iter().any(|(n, _, _)| *n == "sub"));
    assert!(names.iter().any(|(n, _, _)| *n == "chainedA"));
    assert!(names.iter().any(|(n, _, _)| *n == "chainedB"));
    assert!(s.exports.iter().any(|e| {
        e.name == "re"
            && matches!(&e.kind, ExportKind::ReExport { source, imported } if source == "./dep" && imported == "foo")
    }));
    assert!(s.exports.iter().any(|e| {
        e.name == "reAll"
            && matches!(&e.kind, ExportKind::ReExport { source, imported } if source == "./all" && imported == "*")
    }));
    assert!(s
        .exports
        .iter()
        .any(|e| e.name == "aliased" && e.local.as_deref() == Some("other")));
    assert!(names
        .iter()
        .any(|(n, k, _)| *n == "method" && **k == ExportKind::Function));
    assert!(s.exports.iter().any(|e| {
        e.name == "reMember"
            && matches!(&e.kind, ExportKind::ReExport { source, imported } if source == "./m" && imported == "x")
    }));
}

#[test]
fn cjs_module_exports_reexport_and_default_forms() {
    let reexp = syms(r#"module.exports = require("./target");"#);
    assert_eq!(reexp.exports.len(), 1);
    assert_eq!(reexp.exports[0].name, "*");
    assert_eq!(
        reexp.exports[0].kind,
        ExportKind::ReExport {
            source: "./target".to_string(),
            imported: "*".to_string(),
        }
    );

    let cls = syms(r#"module.exports = class MyClass {};"#);
    assert_eq!(cls.exports[0].name, "MyClass");
    assert_eq!(cls.exports[0].kind, ExportKind::Default);

    let func = syms(r#"module.exports = function myFn() {};"#);
    assert_eq!(func.exports[0].name, "myFn");
    assert_eq!(func.exports[0].kind, ExportKind::Default);

    let empty = syms(r#"module.exports = {};"#);
    assert_eq!(empty.exports[0].name, "default");
    assert_eq!(empty.exports[0].kind, ExportKind::Default);
    assert!(!empty.exports[0].is_require);
    assert!(reexp.exports[0].is_require);
}

#[test]
fn export_import_kind_distinguishes_esm_type_and_require() {
    use no_mistakes_ts_facts::extract::ImportKind;
    let s = syms(
        r#"
export { a } from "./esm";
export type { T } from "./types";
exports.cjsNamed = require("./cjs").x;
exports.stub = void 0;
exports.stub = require("./cjs").y;
module.exports = { cjsObj: require("./cjs").z, plain: 1 };
export import eq = require("./cjs");
"#,
    );
    let by_name = |name: &str| s.exports.iter().find(|e| e.name == name).unwrap();
    assert_eq!(by_name("a").import_kind(), ImportKind::Static);
    assert_eq!(by_name("T").import_kind(), ImportKind::Type);
    assert_eq!(by_name("cjsNamed").import_kind(), ImportKind::Require);
    assert_eq!(by_name("stub").import_kind(), ImportKind::Require);
    assert_eq!(by_name("cjsObj").import_kind(), ImportKind::Require);
    assert_eq!(by_name("plain").import_kind(), ImportKind::Static);
    assert_eq!(by_name("eq").import_kind(), ImportKind::Require);
}
