use super::patterns::{
    swift_declaration_regex, swift_function_regex, swift_property_regex, swift_reference_keywords,
    swift_reference_regex,
};
use super::*;

#[test]
fn swift_interpolation_preserves_following_endpoint_and_skips_comments() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-graph-gaps/interpolation.swift");
    let file =
        parse_swift_file_with_sources(&path, None, None, SwiftDemand::analysis(false)).unwrap();
    assert_eq!(file.endpoint_paths, ["/api/live/*"]);
}

#[test]
fn swift_http_gate_survives_bare_regex_lexical_ambiguity() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-http-lexical-gate");
    for name in ["quote-regex.swift", "division.swift"] {
        let file = parse_swift_file_with_sources(
            &root.join(name),
            None,
            None,
            SwiftDemand::analysis(false),
        )
        .expect("fixture should parse");
        assert!(
            file.http_call_facts
                .iter()
                .any(|c| c.method == "GET" && c.path == "/users"),
            "{name}: {:?}",
            file.http_call_facts
        );
    }
}

#[test]
fn compiled_patterns_and_keyword_table_are_reused() {
    assert!(std::ptr::eq(
        swift_declaration_regex(),
        swift_declaration_regex()
    ));
    assert!(std::ptr::eq(
        swift_reference_regex(),
        swift_reference_regex()
    ));
    assert!(std::ptr::eq(swift_function_regex(), swift_function_regex()));
    assert!(std::ptr::eq(swift_property_regex(), swift_property_regex()));
    assert!(std::ptr::eq(
        swift_interpolation_regex(),
        swift_interpolation_regex()
    ));
    assert!(std::ptr::eq(
        swift_reference_keywords(),
        swift_reference_keywords()
    ));
}

#[test]
fn parse_swift_file_handles_import_modifiers_scoped_backticks_nested_comments_and_strings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-graph-gaps/fixture");
    let app = parse_swift_file_with_sources(
        &root.join("Sources/App/App.swift"),
        Some(("App".to_string(), false)),
        None,
        SwiftDemand::analysis(false),
    )
    .expect("App.swift should parse");
    assert_eq!(app.imports, vec!["CLib".to_string(), "Core".to_string()]);
    assert!(app.references.contains(&"myMacro".to_string()));
    assert_eq!(app.endpoint_paths, vec!["/api/v1/live".to_string()]);

    let core = parse_swift_file_with_sources(
        &root.join("Sources/Core/Core.swift"),
        Some(("Core".to_string(), false)),
        None,
        SwiftDemand::analysis(false),
    )
    .expect("Core.swift should parse");
    assert!(core.declarations.contains(&"myMacro".to_string()));
    let macro_idx = core
        .declarations
        .iter()
        .position(|d| d == "myMacro")
        .unwrap();
    assert_eq!(core.declaration_kinds[macro_idx], "macro");

    let tests = parse_swift_file_with_sources(
        &root.join("Tests/AppTests/AppTests.swift"),
        Some(("AppTests".to_string(), true)),
        None,
        SwiftDemand::analysis(false),
    )
    .expect("AppTests.swift should parse");
    assert_eq!(tests.imports, vec!["App".to_string()]);
}

#[test]
fn export_facts_come_from_the_tree_the_frontend_already_parsed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/production-exports-only-used-by-tests/fixture/native/edge-cases/swift-r30063",
    );
    let helpers = parse_swift_file_with_sources(
        &root.join("Sources/Lib/Helpers.swift"),
        None,
        None,
        SwiftDemand::analysis(false),
    )
    .unwrap();
    let names: Vec<_> = helpers
        .exports
        .decls
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(&names[..3], ["helper", "shadowed", "encode"]);
    assert_eq!(
        helpers.exports.decls[2].params.as_ref().map(Vec::len),
        Some(1)
    );

    let uses = parse_swift_file_with_sources(
        &root.join("Sources/Lib/Use.swift"),
        None,
        None,
        SwiftDemand::analysis(false),
    )
    .unwrap();
    assert!(uses.exports.calls.iter().any(|c| c.name == "encode"));
    assert!(
        !uses.exports.bare_refs.contains("helper"),
        "a local binding is not a use"
    );
    assert!(
        !uses.exports.bare_refs.contains("label"),
        "an argument label is not a use"
    );
    assert!(uses.exports.unanalyzable.is_empty());
}

#[test]
fn swift_aliases_and_qualified_references_keep_their_owners() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/name-resolution/Labels.swift");
    let facts = parse_swift_file_with_sources(&path, None, None, SwiftDemand::analysis(false))
        .unwrap()
        .exports;
    insta::assert_debug_snapshot!((facts.typealiases, facts.qualified_refs, facts.bare_refs));
}
