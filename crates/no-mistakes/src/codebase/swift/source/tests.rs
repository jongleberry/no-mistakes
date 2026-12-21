use super::patterns::{
    swift_declaration_regex, swift_function_regex, swift_property_regex, swift_reference_keywords,
    swift_reference_regex,
};
use super::*;

#[test]
fn swift_interpolation_preserves_following_endpoint_and_skips_comments() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-graph-gaps/interpolation.swift");
    let file = parse_swift_file_with_sources(&path, None, None).unwrap();
    assert_eq!(file.endpoint_paths, ["/api/live/*"]);
}

#[test]
fn compiled_patterns_and_keyword_table_are_reused() {
    assert!(std::ptr::eq(swift_import_regex(), swift_import_regex()));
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
    )
    .expect("App.swift should parse");
    assert_eq!(app.imports, vec!["CLib".to_string(), "Core".to_string()]);
    assert!(app.references.contains(&"myMacro".to_string()));
    assert_eq!(app.endpoint_paths, vec!["/api/v1/live".to_string()]);

    let core = parse_swift_file_with_sources(
        &root.join("Sources/Core/Core.swift"),
        Some(("Core".to_string(), false)),
        None,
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
    )
    .expect("AppTests.swift should parse");
    assert_eq!(tests.imports, vec!["App".to_string()]);
}
