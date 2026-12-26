use std::path::PathBuf;

use clap::ValueEnum;

use crate::cli::Format;
use crate::codebase::dependencies::{
    run_json, Direction, RelationshipArg, TraverseArgs, TraverseProjection,
};

fn changed_root(change: &str) -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-computed-name/fixture");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    std::fs::copy(
        fixture.path().join("changes").join(change),
        fixture.path().join("shop/Package.swift"),
    )
    .unwrap();
    fixture
}

fn dependents_json(
    root: &std::path::Path,
    file: &str,
    relationships: Vec<RelationshipArg>,
) -> serde_json::Value {
    let output = run_json(
        TraverseArgs {
            files: vec![PathBuf::from(file)],
            file_symbols: Vec::new(),
            file_entrypoints_are_structured: Vec::new(),
            root: Some(root.to_path_buf()),
            tsconfig: None,
            depth: None,
            filters: Vec::new(),
            target_modules: Vec::new(),
            tests: Vec::new(),
            format: Some(Format::Json),
            json: true,
            relationships,
            include_symbols: false,
            candidate_include: Vec::new(),
            candidate_exclude: Vec::new(),
            projection: TraverseProjection::Graph,
            timings: false,
        },
        Direction::Dependents,
    )
    .unwrap();
    serde_json::from_str(&output).unwrap()
}

#[test]
fn dependents_report_manifest_gaps_in_structured_diagnostics() {
    let fixture = changed_root("store-dep-computed-first.swift");
    let root = fixture.path().canonicalize().unwrap();
    let value = dependents_json(&root, "shop/Sources/CoreUI/Badge.swift", Vec::new());
    let diagnostics = value["diagnostics"].as_array().unwrap();
    let manifest = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["kind"].as_str() == Some("swift-manifest-incomplete"));
    let manifest = manifest.unwrap_or_else(|| panic!("missing diagnostic: {value}"));
    assert_eq!(manifest["file"].as_str(), Some("shop/Package.swift"));
    assert_eq!(manifest["line"].as_u64(), Some(11));
    assert!(
        manifest["detail"]
            .as_str()
            .unwrap()
            .contains("Some dependencies of this target cannot be read"),
        "{manifest}"
    );
}

#[test]
fn dependents_without_swift_gaps_report_no_swift_diagnostics() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-computed-name/fixture");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let value = dependents_json(&root, "shop/Sources/Core/Price.swift", Vec::new());
    let diagnostics = value["diagnostics"].as_array().unwrap();
    assert!(
        diagnostics.iter().all(|diagnostic| {
            !matches!(
                diagnostic["kind"].as_str(),
                Some("swift-manifest-incomplete") | Some("swift-xcode-incomplete")
            )
        }),
        "{value}"
    );
    // The static manifest reads fully, so the dependency edge is in the graph.
    let files = value["files"].as_array().unwrap();
    assert!(
        files
            .iter()
            .any(|entry| { entry["path"].as_str() == Some("shop/Sources/Store/Shelf.swift") }),
        "{value}"
    );
}

/// Each filter whose edges come from Swift facts reports the gap. A new filter
/// that is not listed here must not use them.
#[test]
fn every_relationship_filter_that_reads_swift_facts_reports_manifest_gaps() {
    let fixture = changed_root("store-dep-computed-first.swift");
    let root = fixture.path().canonicalize().unwrap();
    for relationship in RelationshipArg::value_variants() {
        let name = relationship.to_possible_value().unwrap();
        let name = name.get_name();
        let value = dependents_json(
            &root,
            "shop/Sources/CoreUI/Badge.swift",
            vec![*relationship],
        );
        let diagnostics = value["diagnostics"].as_array().unwrap();
        let lines: Vec<_> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic["kind"] == "swift-manifest-incomplete")
            .map(|diagnostic| diagnostic["line"].as_u64())
            .collect();
        let reads_swift = ["all", "http", "route", "swift"].contains(&name);
        let expected = if reads_swift {
            vec![Some(11)]
        } else {
            Vec::new()
        };
        assert_eq!(lines, expected, "{name}: {value}");
    }
}

#[test]
fn dependents_name_a_mistyped_folder_even_when_no_package_loads() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-missing-package/fixture");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let query = |config| {
        std::fs::copy(root.join(config), root.join(".no-mistakes.yml")).unwrap();
        dependents_json(&root, "garden/Sources/Garden/Seed.swift", Vec::new())
    };
    for (config, folder) in [("mistyped.yml", "gardne"), ("root.yml", ".")] {
        let value = query(config);
        let diagnostics = value["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{value}");
        assert_eq!(diagnostics[0]["kind"], "swift-manifest-incomplete");
        assert_eq!(diagnostics[0]["file"], folder);
        assert!(diagnostics[0]["detail"]
            .as_str()
            .unwrap()
            .contains("tests.swift.packages"));
    }
    let clean = query("correct.yml");
    assert!(
        clean["diagnostics"].as_array().unwrap().is_empty(),
        "{clean}"
    );
    assert_eq!(
        clean["files"][0]["path"],
        "garden/Tests/GardenTests/SeedTests.swift"
    );
}

#[test]
fn dependents_report_a_manifest_that_cannot_be_read() {
    let fixture = changed_root("store-not-utf8.swift.fixture");
    let root = fixture.path().canonicalize().unwrap();
    let value = dependents_json(
        &root,
        "shop/Sources/Core/Price.swift",
        vec![RelationshipArg::Swift],
    );
    let diagnostics = value["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{value}");
    assert_eq!(diagnostics[0]["kind"], "swift-manifest-incomplete");
    assert_eq!(diagnostics[0]["file"], "shop/Package.swift");
    assert!(diagnostics[0]["line"].is_null(), "{value}");
    let detail = diagnostics[0]["detail"].as_str().unwrap();
    assert!(detail.contains("The file cannot be read"), "{detail}");
}
