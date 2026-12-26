use super::{
    call_val, caller_files, dead_row, dead_val, export_kind, export_names, impact_val,
    malformed_root, root, symbols_val,
};
use crate::codebase::symbols::ExportKindArg;

#[test]
fn rust_signature_follows_inline_path_module_re_export() {
    let fixture = no_mistakes_invocation::RepoPath::resolve_os_path(&root(), "orchid");
    let report = impact_val(&fixture, "src/grove/inner/leaf.rs", "sprout");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["src/grove.rs", "src/garden.rs"]
    );
}

#[test]
fn rust_signature_follows_path_module_re_export() {
    let fixture = no_mistakes_invocation::RepoPath::resolve_os_path(&root(), "orchid");
    let report = impact_val(&fixture, "src/bloom.rs", "bud");
    assert_eq!(
        caller_files(&report["productionCallers"]),
        ["src/lib.rs", "src/garden.rs"]
    );
    assert!(report["exports"].as_array().unwrap().iter().any(|row| {
        row["file"] == "src/lib.rs" && row["symbol"] == "flower" && row["line"] == 2
    }));
}

#[test]
fn rust_lowercase_refs_kinds_string_counter_cases_and_impact() {
    let root = root();
    let syms = symbols_val(&root, "rustpkg/src/greeter.rs", Vec::new());
    for (name, kind) in [
        ("format_greeting", "function"),
        ("unused_greeting", "function"),
        ("string_only_fn", "function"),
        ("Greeter", "struct"),
        ("GreetingStyle", "enum"),
        ("Formatter", "interface"),
        ("GreetingResult", "type"),
        ("DEFAULT_PREFIX", "const"),
        ("GLOBAL_COUNTER", "var"),
        ("sub", "module"),
        ("greeting_tag", "macro"),
        ("new", "function"),
        ("MAX_LEN", "const"),
        ("api", "module"),
        ("serve", "function"),
        ("MacroOnlyTarget", "struct"),
        ("FORMAT_ONLY_LIMIT", "const"),
    ] {
        assert_eq!(export_kind(&syms, name), kind, "{name}");
    }
    assert!(!export_names(&syms).contains(&"private_impl_helper"));
    let funcs = symbols_val(
        &root,
        "rustpkg/src/greeter.rs",
        vec![ExportKindArg::Function],
    );
    assert_eq!(
        export_names(&funcs),
        vec![
            "format_greeting",
            "new",
            "serve",
            "string_only_fn",
            "unused_greeting"
        ]
    );
    let lib_syms = symbols_val(&root, "rustpkg/src/lib.rs", vec![ExportKindArg::ReExport]);
    assert_eq!(export_names(&lib_syms), vec!["format_greeting"]);

    let dead = dead_val(
        &root,
        "rustpkg/src/greeter.rs",
        &[
            "format_greeting",
            "unused_greeting",
            "string_only_fn",
            "new",
            "serve",
            "MacroOnlyTarget",
            "FORMAT_ONLY_LIMIT",
        ],
    );
    assert_eq!(dead_row(&dead, "format_greeting")["referenced"], true);
    assert_eq!(dead_row(&dead, "format_greeting")["importerCount"], 3);
    assert_eq!(dead_row(&dead, "unused_greeting")["referenced"], false);
    assert_eq!(dead_row(&dead, "string_only_fn")["referenced"], false);
    assert_eq!(dead_row(&dead, "new")["referenced"], true);
    assert_eq!(dead_row(&dead, "serve")["referenced"], true);
    assert_eq!(dead_row(&dead, "MacroOnlyTarget")["referenced"], true);
    assert_eq!(dead_row(&dead, "FORMAT_ONLY_LIMIT")["referenced"], true);

    let macro_calls = call_val(&root, "rustpkg/src/greeter.rs", "MacroOnlyTarget");
    assert_eq!(
        caller_files(&macro_calls["callSites"]),
        vec!["rustpkg/src/macro_caller.rs"]
    );
    let new_calls = call_val(&root, "rustpkg/src/greeter.rs", "new");
    assert_eq!(
        caller_files(&new_calls["callSites"]),
        vec!["rustpkg/src/service.rs"]
    );
    let serve_calls = call_val(&root, "rustpkg/src/greeter.rs", "serve");
    assert_eq!(
        caller_files(&serve_calls["callSites"]),
        vec!["rustpkg/src/service.rs"]
    );

    let calls = call_val(&root, "rustpkg/src/greeter.rs", "format_greeting");
    let files = caller_files(&calls["callSites"]);
    assert_eq!(
        files,
        vec![
            "rustpkg/src/alias_api.rs",
            "rustpkg/src/lib.rs",
            "rustpkg/src/service.rs"
        ]
    );
    assert!(!files.contains(&"rustpkg/src/isolated.rs"));
    let greeter_calls = call_val(&root, "rustpkg/src/greeter.rs", "Greeter");
    assert!(!caller_files(&greeter_calls["callSites"]).contains(&"rustpkg/src/isolated.rs"));
    assert!(
        call_val(&root, "rustpkg/src/greeter.rs", "string_only_fn")["callSites"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let impact = impact_val(&root, "rustpkg/src/greeter.rs", "format_greeting");
    assert_eq!(impact["definition"]["kind"], "function");
    let exports = impact["exports"].as_array().unwrap();
    assert!(exports
        .iter()
        .any(|e| e["file"] == "rustpkg/src/lib.rs" && e["kind"] == "re-export"));
    assert!(exports.iter().any(|e| {
        e["file"] == "rustpkg/src/alias_api.rs"
            && e["symbol"] == "greet"
            && e["kind"] == "re-export"
    }));
    assert!(!exports.iter().any(|e| e["symbol"] == "unrelated_greet"));
    let prod = caller_files(&impact["productionCallers"]);
    assert_eq!(
        prod,
        vec![
            "rustpkg/src/alias_api.rs",
            "rustpkg/src/lib.rs",
            "rustpkg/src/service.rs",
            "rustpkg/src/alias_caller.rs"
        ]
    );
    assert!(!prod.contains(&"rustpkg/src/unrelated_alias_caller.rs"));
    assert!(impact["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["file"] == "rustpkg/src/alias_caller.rs" && c["depth"] == 2));
    assert_eq!(
        caller_files(&impact["suggestedTests"]),
        vec!["rustpkg/tests/service_test.rs"]
    );
    assert_eq!(impact["suggestedTests"][0]["depth"], 2);

    let greeter_impact = impact_val(&root, "rustpkg/src/greeter.rs", "Greeter");
    assert_eq!(
        caller_files(&greeter_impact["testCallers"]),
        vec!["rustpkg/tests/service_test.rs"]
    );
    let unused_impact = impact_val(&root, "rustpkg/src/greeter.rs", "unused_greeting");
    assert_eq!(unused_impact["warnings"][0]["type"], "no-suggested-tests");
}

#[test]
fn rust_malformed_file_uses_syntax_masked_fallback() {
    let root = malformed_root();
    let syms = symbols_val(&root, "src/lib.rs", Vec::new());
    assert_eq!(export_kind(&syms, "broken_helper"), "function");
    assert_eq!(export_kind(&syms, "broken_macro"), "macro");
    let dead = dead_val(
        &root,
        "src/target.rs",
        &["broken_target", "string_only_malformed"],
    );
    assert_eq!(dead_row(&dead, "broken_target")["referenced"], true);
    assert_eq!(dead_row(&dead, "broken_target")["importerCount"], 2);
    assert_eq!(
        dead_row(&dead, "string_only_malformed")["referenced"],
        false
    );
}

#[test]
fn only_template_captures_count_at_the_literal_line() {
    let root = root();
    let file = "rustpkg/src/greeter.rs";
    assert_eq!(
        call_val(&root, file, "FORMAT_ONLY_LIMIT")["callSites"][0]["line"],
        10
    );
    assert_eq!(
        call_val(&root, file, "SECOND_LIMIT")["callSites"][0]["line"],
        11
    );
    assert_eq!(
        call_val(&root, file, "HEX_ESCAPE_LIMIT")["callSites"][0]["line"],
        12
    );
    assert_eq!(
        call_val(&root, file, "UNICODE_ESCAPE_LIMIT")["callSites"][0]["line"],
        12
    );
    assert_eq!(
        call_val(&root, file, "CONTINUATION_LIMIT")["callSites"][0]["line"],
        14
    );
    assert_eq!(
        call_val(&root, file, "RAW_TEMPLATE_LIMIT")["callSites"][0]["line"],
        15
    );
    let dead = dead_val(&root, file, &[]);
    for unused in ["SAMPLE_LIMIT", "ESCAPED_DOUBLE_BRACE", "cafe"] {
        assert_eq!(dead_row(&dead, unused)["referenced"], false, "{unused}");
    }
}
