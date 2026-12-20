use super::super::signature_impact::write_signature_impact;
use super::super::symbols_json;
use super::{root, symbol_args};
use crate::cli::Format;
use crate::codebase::symbols::{ExportKindArg, SymbolsMode};
use std::path::{Path, PathBuf};

#[test]
fn signature_impact_errors_and_formats() {
    let root = root();
    let mut args = symbol_args(&root, "rustpkg/src/greeter.rs");
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("format_greeting".to_string());
    for fmt in [
        Format::Json,
        Format::Yml,
        Format::Paths,
        Format::Md,
        Format::Human,
    ] {
        let mut buf = Vec::new();
        write_signature_impact(&args, None, fmt, &mut buf).unwrap();
        assert!(!buf.is_empty(), "{fmt:?}");
    }

    let mut missing_sym = symbol_args(&root, "rustpkg/src/greeter.rs");
    missing_sym.mode = SymbolsMode::SignatureImpact;
    assert!(symbols_json(&missing_sym).is_err());

    let mut unknown = symbol_args(&root, "rustpkg/src/greeter.rs");
    unknown.mode = SymbolsMode::SignatureImpact;
    unknown.symbol = Some("NoSuch".to_string());
    assert!(symbols_json(&unknown)
        .unwrap_err()
        .to_string()
        .contains("not exported"));

    let mut multi = symbol_args(&root, "rustpkg/src/greeter.rs");
    multi.mode = SymbolsMode::SignatureImpact;
    multi.symbol = Some("Greeter".to_string());
    multi.files.push(PathBuf::from("rustpkg/src/lib.rs"));
    assert!(symbols_json(&multi)
        .unwrap_err()
        .to_string()
        .contains("exactly one"));

    let mut mixed = symbol_args(&root, "rustpkg/src/greeter.rs");
    mixed.files.push(PathBuf::from("ts/entry.ts"));
    assert!(symbols_json(&mixed).is_err());

    let mut py_impact = symbol_args(&root, "python/greeter.py");
    py_impact.mode = SymbolsMode::SignatureImpact;
    py_impact.symbol = Some("Greeter".to_string());
    assert!(symbols_json(&py_impact)
        .unwrap_err()
        .to_string()
        .contains("python"));

    for (arg, expected) in [
        (ExportKindArg::Function, "function"),
        (ExportKindArg::Class, "class"),
        (ExportKindArg::Const, "const"),
        (ExportKindArg::Let, "let"),
        (ExportKindArg::Var, "var"),
        (ExportKindArg::Type, "type"),
        (ExportKindArg::Interface, "interface"),
        (ExportKindArg::Enum, "enum"),
        (ExportKindArg::Default, "default"),
        (ExportKindArg::ReExport, "re-export"),
        (ExportKindArg::Struct, "struct"),
        (ExportKindArg::Module, "module"),
        (ExportKindArg::Macro, "macro"),
        (ExportKindArg::Property, "property"),
        (ExportKindArg::Delegate, "delegate"),
    ] {
        assert_eq!(arg.as_str(), expected);
        assert!(arg.matches_lang_kind(expected));
    }
}

#[test]
fn prepared_lang_entrypoints_match_standalone_queries() {
    let root = root();
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let visible = session.visible_paths(&root);
    let config = session.config(&root, None).unwrap();
    let sources = session.dataset(&root).sources_for(&root);
    let ctx = || super::super::PreparedLangContext {
        root: &root,
        config: &config,
        visible_paths: &visible,
        sources: &sources,
        session: &session,
    };
    let syms = super::super::symbols_json_with_prepared(
        &symbol_args(&root, "rustpkg/src/greeter.rs"),
        ctx(),
    )
    .unwrap()
    .unwrap();
    let standalone = symbols_json(&symbol_args(&root, "rustpkg/src/greeter.rs"))
        .unwrap()
        .unwrap();
    assert_eq!(syms, standalone);

    let mut impact = symbol_args(&root, "rustpkg/src/greeter.rs");
    impact.mode = SymbolsMode::SignatureImpact;
    impact.symbol = Some("format_greeting".to_string());
    assert_eq!(
        super::super::symbols_json_with_prepared(&impact, ctx())
            .unwrap()
            .unwrap(),
        symbols_json(&impact).unwrap().unwrap()
    );
    assert!(
        super::super::symbols_json_with_prepared(&symbol_args(&root, "ts/entry.ts"), ctx())
            .unwrap()
            .is_none()
    );

    let calls = crate::codebase::queries::call_sites::language_report_with_prepared(
        Path::new("rustpkg/src/greeter.rs"),
        "format_greeting",
        ctx(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        serde_json::to_value(calls).unwrap()["callSites"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(
        crate::codebase::queries::call_sites::language_report_with_prepared(
            Path::new("ts/entry.ts"),
            "run",
            ctx(),
        )
        .unwrap()
        .is_none()
    );

    let dead = crate::codebase::queries::dead_exports::language_report_with_prepared(
        Path::new("rustpkg/src/greeter.rs"),
        &["format_greeting".to_string()],
        ctx(),
    )
    .unwrap()
    .unwrap();
    assert!(!serde_json::to_value(dead).unwrap()["anyDead"]
        .as_bool()
        .unwrap());
    assert!(
        crate::codebase::queries::dead_exports::language_report_with_prepared(
            Path::new("ts/entry.ts"),
            &["run".to_string()],
            ctx(),
        )
        .unwrap()
        .is_none()
    );

    let checkout_rel =
        PathBuf::from("../../fixtures/lang-frontends/non-ts-symbols/rustpkg/src/greeter.rs");
    let mut cwd_syms = symbol_args(&root, "rustpkg/src/greeter.rs");
    cwd_syms.files = vec![checkout_rel.clone()];
    assert_eq!(
        super::super::symbols_json_with_prepared(&cwd_syms, ctx())
            .unwrap()
            .unwrap(),
        symbols_json(&cwd_syms).unwrap().unwrap()
    );

    let mut cwd_impact = symbol_args(&root, "rustpkg/src/greeter.rs");
    cwd_impact.files = vec![checkout_rel];
    cwd_impact.mode = SymbolsMode::SignatureImpact;
    cwd_impact.symbol = Some("format_greeting".to_string());
    assert_eq!(
        super::super::symbols_json_with_prepared(&cwd_impact, ctx())
            .unwrap()
            .unwrap(),
        symbols_json(&cwd_impact).unwrap().unwrap()
    );

    let missing = symbol_args(&root, "rustpkg/src/does_not_exist.rs");
    assert!(super::super::symbols_json_with_prepared(&missing, ctx())
        .unwrap_err()
        .to_string()
        .contains("not a file:"));
}
