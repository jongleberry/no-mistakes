use super::*;

fn syms(src: &str) -> FileSymbols {
    extract_symbols(src, false).unwrap()
}

#[test]
fn cjs_module_exports_replacement_and_rebinding() {
    let replaced = syms(
        r#"
exports.droppedBefore = 1;
module.exports = {
  __esModule: true,
  used,
  aliased: other,
  method() {},
  reMember: require("./m").x,
  objVal: 1,
};
exports.droppedAfter = 2;
module.exports.after = 3;
"#,
    );
    assert!(!replaced.incomplete_cjs_exports);
    let r_names: Vec<&str> = replaced.exports.iter().map(|e| e.name.as_str()).collect();
    assert!(!r_names.contains(&"__esModule"));
    assert!(!r_names.contains(&"droppedBefore"));
    assert!(!r_names.contains(&"droppedAfter"));
    assert!(r_names.contains(&"used"));
    assert!(r_names.contains(&"after"));
    assert!(replaced
        .exports
        .iter()
        .any(|e| e.name == "aliased" && e.local.as_deref() == Some("other")));
    assert!(replaced
        .exports
        .iter()
        .any(|e| e.name == "method" && e.kind == ExportKind::Function));
    assert!(replaced.exports.iter().any(|e| {
        e.name == "reMember"
            && matches!(&e.kind, ExportKind::ReExport { source, imported } if source == "./m" && imported == "x")
    }));

    let rebound = syms(
        r#"
exports.dropped = 1;
module.exports = { kept: 1 };
exports = module.exports;
exports.rebound = 2;
"#,
    );
    assert!(!rebound.incomplete_cjs_exports);
    let rebound_names: Vec<&str> = rebound.exports.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(rebound_names, vec!["kept", "rebound"]);

    let chained_both = syms(
        r#"
exports.dropped = 1;
module.exports = exports = { kept: 1 };
exports.added = 2;
"#,
    );
    assert!(!chained_both.incomplete_cjs_exports);
    let cb_names: Vec<&str> = chained_both
        .exports
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(cb_names, vec!["kept", "added"]);

    let chained_rev = syms(
        r#"
exports.dropped = 1;
exports = module.exports = { kept: 1 };
exports.added = 2;
"#,
    );
    assert!(!chained_rev.incomplete_cjs_exports);
    let reversed_names: Vec<&str> = chained_rev
        .exports
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(reversed_names, vec!["kept", "added"]);

    let restore_detached = syms(
        r#"
module.exports = { temp: 1 };
module.exports = exports;
"#,
    );
    assert!(restore_detached.incomplete_cjs_exports);
    assert!(restore_detached.exports.is_empty());

    let restore_bound = syms(
        r#"
exports.stay = 1;
module.exports = exports;
"#,
    );
    assert!(!restore_bound.incomplete_cjs_exports);
    assert_eq!(restore_bound.exports[0].name, "stay");
}

#[test]
fn cjs_incomplete_export_shapes_and_complete_counters() {
    for src in [
        "Object.assign(module.exports, extra);",
        "Object.defineProperty(exports, 'dyn', { value: 1 });",
        "Object.defineProperties(module.exports, defs);",
        "Reflect.defineProperty(exports, 'dyn', { value: 1 });",
        "exports[key] = 1;",
        "module.exports[key] = 1;",
        "exports.x ||= 1;",
        "if (flag) { module.exports.cond = 1; }",
        "(() => { exports.nested = 1; })();",
        "try { exports.t = 1; } catch (e) {}",
        "for (let i = 0; i < 1; i++) { exports.f = i; }",
        "for (const k in obj) { exports.fi = k; }",
        "for (const v of list) { exports.fo = v; }",
        "function f() { exports.inner = 1; }",
    ] {
        let s = syms(src);
        assert!(s.incomplete_cjs_exports, "expected incomplete for: {src}");
    }

    let spread_only = syms("module.exports = { ...other };");
    assert!(spread_only.incomplete_cjs_exports);
    assert!(spread_only.exports.is_empty());

    let spread_mixed = syms("module.exports = { keep: 1, ...other };");
    assert!(spread_mixed.incomplete_cjs_exports);
    assert_eq!(spread_mixed.exports.len(), 1);
    assert_eq!(spread_mixed.exports[0].name, "keep");

    let computed_prop = syms("module.exports = { [key]: 1 };");
    assert!(computed_prop.incomplete_cjs_exports);
    assert!(computed_prop.exports.is_empty());

    let computed_method = syms("module.exports = { [key]() {} };");
    assert!(computed_method.incomplete_cjs_exports);
    assert!(computed_method.exports.is_empty());

    let ts_spread = syms("export = { ...other };");
    assert!(ts_spread.incomplete_cjs_exports);
    assert!(ts_spread.exports.is_empty());

    for src in [
        r#"Object.defineProperty(exports, "__esModule", { value: true }); exports.ok = 1;"#,
        "function helper(exports) { exports.x = 1; } module.exports = { helper };",
        "const f = (module) => { module.exports = 1; }; module.exports = { f };",
        "if (ok) { const exports = {}; exports.x = 1; } exports.real = 1;",
        "function f() { var exports = {}; exports.x = 1; } exports.real = 1;",
        "module.exports = { kept: 1 }; Object.assign(exports, extra);",
        "module.exports = { kept: 1 }; exports[key] = 1;",
        "Object.assign(other, extra);",
        "if (ok) { exports.__esModule = true; }",
        "try { foo(); } catch (exports) { exports.msg = 1; }",
        "for (let exports of items) { exports.seen = true; }",
        "for (let exports = { n: 0 }; exports.n < 1; exports.n++) { exports.seen = true; }",
        "for (const exports in items) { exports.seen = true; }",
        "if (ok) { exports['__esModule'] = true; }",
        "function f() { if (ok) { var exports = {}; } else { exports.x = 1; } }",
        "function f() { try { var module = { exports: {} }; } catch (e) {} finally { module.exports = 1; } }",
        "if (ok) { function exports() {} exports.x = 1; }",
        "if (ok) { class module {} module.exports = 1; }",
        "const f = (...exports) => { exports.x = 1; };",
        "function f(...exports) { exports.x = 1; }",
        "Object.defineProperty(module['exports'], '__esModule', { value: true });",
        "const f = function exports() { exports.x = 1; };",
    ] {
        let s = syms(src);
        assert!(!s.incomplete_cjs_exports, "expected complete for: {src}");
    }
}
