use super::super::{parse_swift_file_with_sources, parse_tree, SwiftDemand};
use super::extract_declarations;
use crate::codebase::lang_frontends::declaration_lines::unzip_declaration_records;
use std::path::{Path, PathBuf};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-declaration-scoping/packages/kit/Sources/Kit")
}

fn extract_fixture(path: &Path) -> (Vec<String>, Vec<&'static str>) {
    let source = std::fs::read_to_string(path).expect("Swift fixture file should read");
    let declaration_mask = crate::codebase::rules::swift_declaration_mask(&source);
    let tree = parse_tree(&source);
    let (names, _, kinds) =
        unzip_declaration_records(extract_declarations(&tree, &source, &declaration_mask));
    (names, kinds)
}

fn decl_names(path: &Path) -> (Vec<String>, bool) {
    let (names, _) = extract_fixture(path);
    let file = parse_swift_file_with_sources(
        path,
        Some(("Kit".into(), false)),
        None,
        SwiftDemand::analysis(false),
    )
    .expect("Swift fixture file should parse");
    (names, file.has_parse_error)
}

fn kind_of(path: &Path, target: &str) -> &'static str {
    let (names, kinds) = extract_fixture(path);
    let idx = names
        .iter()
        .position(|name| name == target)
        .unwrap_or_else(|| panic!("missing declaration `{target}` in {names:?}"));
    kinds[idx]
}

#[test]
fn ast_declarations_keep_visible_members_and_drop_locals_and_private_items() {
    let path = fixture_dir().join("Models.swift");
    let (names, has_err) = decl_names(&path);
    assert!(!has_err, "Models.swift must parse without errors");
    for expected in [
        "Payload",
        "body",
        "Counter",
        "count",
        "label",
        "stage",
        "increment",
        "computedLabel",
        "resetCounter",
        "defaultBanner",
        "formatBanner",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "expected `{expected}` in {names:?}"
        );
    }
    for hidden in [
        "step",
        "draft",
        "zero",
        "trimmed",
        "internalSecret",
        "internalAudit",
        "hiddenExtensionHelper",
        "privateBanner",
        "filePrivateBanner",
        "PrivateBox",
        "boxValue",
    ] {
        assert!(
            !names.iter().any(|n| n == hidden),
            "unexpected `{hidden}` in {names:?}"
        );
    }
    assert_eq!(kind_of(&path, "Payload"), "struct");
    assert_eq!(kind_of(&path, "Counter"), "class");
    assert_eq!(kind_of(&path, "count"), "var");
    assert_eq!(kind_of(&path, "body"), "let");
    assert_eq!(kind_of(&path, "increment"), "function");
}

#[test]
fn ast_declarations_extract_protocols_enums_typealiases_macros_and_tuple_bindings() {
    let path = fixture_dir().join("Declarations.swift");
    let (names, has_err) = decl_names(&path);
    assert!(!has_err, "Declarations.swift must parse without errors");
    for (expected, expected_kind) in [
        ("Renderable", "interface"),
        ("renderedTitle", "var"),
        ("renderSummary", "function"),
        ("BannerID", "type"),
        ("BannerKind", "enum"),
        ("badge", "var"),
        ("traceBanner", "macro"),
        ("leftBound", "let"),
        ("rightBound", "let"),
    ] {
        assert_eq!(
            kind_of(&path, expected),
            expected_kind,
            "unexpected kind for `{expected}` in {names:?}"
        );
    }
    for hidden in [
        "PrivateRenderable",
        "secretTitle",
        "secretSummary",
        "HiddenAlias",
    ] {
        assert!(
            !names.iter().any(|n| n == hidden),
            "unexpected `{hidden}` in {names:?}"
        );
    }
}

#[test]
fn ast_declarations_handle_valid_interpolation_regex_and_balanced_conditional() {
    let interp = fixture_dir().join("InterpolationAndRegex.swift");
    let (names, has_err) = decl_names(&interp);
    assert!(!has_err, "InterpolationAndRegex.swift must parse cleanly");
    for expected in ["TemplateFormatter", "render", "afterTemplate"] {
        assert!(
            names.iter().any(|n| n == expected),
            "expected `{expected}` in {names:?}"
        );
    }
    for hidden in ["greeting", "interpLocal", "matcher"] {
        assert!(
            !names.iter().any(|n| n == hidden),
            "unexpected `{hidden}` in {names:?}"
        );
    }

    let cond = fixture_dir().join("BalancedConditional.swift");
    let (names, has_err) = decl_names(&cond);
    assert!(!has_err, "BalancedConditional.swift must parse cleanly");
    for expected in ["DebugPanel", "debugTitle", "open"] {
        assert!(
            names.iter().any(|n| n == expected),
            "expected `{expected}` in {names:?}"
        );
    }
    assert!(
        !names.iter().any(|n| n == "condLocal"),
        "unexpected `condLocal` in {names:?}"
    );
}

#[test]
fn syntax_errors_fall_back_to_wider_declaration_scan() {
    for (file, expected) in [
        (
            "FallbackInterpolation.swift",
            &["brokenInterpSample", "interpFallbackToken"][..],
        ),
        (
            "FallbackRegex.swift",
            &["RegexScanner", "scan", "regexFallbackToken"][..],
        ),
        (
            "FallbackConditional.swift",
            &["SplitBox", "splitTitle", "run", "splitFallbackToken"][..],
        ),
    ] {
        let path = fixture_dir().join(file);
        let (names, has_err) = decl_names(&path);
        assert!(has_err, "{file} must trigger syntax-error fallback");
        for name in expected {
            assert!(
                names.iter().any(|n| n == *name),
                "{file}: expected fallback declaration `{name}` in {names:?}"
            );
        }
    }
}
