use super::super::{compute_with_config, render, run_json, DeadExportsArgs};
use super::{is_declaration_file, StorybookCollector};
use crate::cli::Format;
use std::path::{Path, PathBuf};

fn retained_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/retained-exports")
        .join(name)
}

fn storybook_args(project: &str, file: &str, names: &[&str]) -> DeadExportsArgs {
    DeadExportsArgs {
        file: PathBuf::from(file),
        names: names.iter().map(|name| (*name).to_string()).collect(),
        root: Some(retained_fixture(project)),
        tsconfig: None,
        format: None,
        json: false,
    }
}

fn run_storybook(project: &str, file: &str, names: &[&str]) -> serde_json::Value {
    serde_json::from_str(&run_json(storybook_args(project, file, names)).unwrap()).unwrap()
}

#[test]
fn storybook_missing_config_records_operational_gap_and_keeps_unrelated_dead() {
    let preview = run_storybook("storybook-missing", ".storybook/preview.ts", &[]);
    assert_eq!(preview["partial"], true);
    assert_eq!(preview["anyDead"], true);
    let gaps = preview["incompleteFiles"].as_array().unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0]["file"], ".storybook/missing.ts");
    assert_eq!(gaps[0]["reason"], "operational-error");

    let story = run_storybook("storybook-missing", "src/Panel.stories.ts", &[]);
    assert_eq!(story["partial"], true);
    assert_eq!(story["anyDead"], false);
    assert_eq!(story["incompleteFiles"][0]["file"], ".storybook/missing.ts");
    assert_eq!(story["incompleteFiles"][0]["reason"], "operational-error");

    let util = run_storybook("storybook-missing", "src/utils.ts", &[]);
    assert_eq!(util["partial"], false);
    assert_eq!(util["anyDead"], true);
}

#[test]
fn storybook_unreadable_stories_and_parse_errors_report_deduplicated_gaps() {
    let maybe = run_storybook("storybook-ambiguous", "extra/Maybe.stories.ts", &[]);
    assert_eq!(maybe["partial"], true);
    assert_eq!(maybe["anyDead"], false);
    assert_eq!(maybe["incompleteFiles"][0]["file"], ".storybook/main.ts");
    assert_eq!(maybe["incompleteFiles"][0]["reason"], "unresolved-glob");

    let reassigned = run_storybook("storybook-reassigned-main", "src/Panel.stories.ts", &[]);
    assert_eq!(reassigned["partial"], true);
    assert_eq!(reassigned["anyDead"], false);
    assert_eq!(
        reassigned["incompleteFiles"][0]["file"],
        ".storybook/main.ts"
    );
    assert_eq!(
        reassigned["incompleteFiles"][0]["reason"],
        "unresolved-glob"
    );

    let broken = run_storybook("storybook-broken", "src/Panel.stories.ts", &[]);
    assert_eq!(broken["partial"], true);
    assert_eq!(broken["anyDead"], false);
    let main_gaps: Vec<_> = broken["incompleteFiles"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|gap| gap["file"] == ".storybook/main.ts")
        .collect();
    assert_eq!(main_gaps.len(), 1, "{broken}");
    assert_eq!(main_gaps[0]["reason"], "parse-error");
}

#[test]
fn storybook_human_output_and_reused_parse_count() {
    let root = retained_fixture("storybook-active").canonicalize().unwrap();
    let mut query = storybook_args(
        "storybook-active",
        "src/Panel.stories.ts",
        &["default", "Basic"],
    );
    query.root = Some(root.clone());
    crate::ast::begin_parse_count(&root);
    let report = compute_with_config(&query, None).unwrap();
    let counts = crate::ast::finish_parse_count(&root);
    assert!(!report.any_dead);
    assert_eq!(
        counts.get(&root.join(".storybook/main.ts")).copied(),
        Some(1)
    );
    assert_eq!(
        counts.get(&root.join("src/Panel.stories.ts")).copied(),
        Some(1)
    );
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(
        text.contains("default: retained (storybook-story, 0 importers)"),
        "{text}"
    );
    assert!(
        text.contains("Basic: retained (storybook-story, 0 importers)"),
        "{text}"
    );
    assert!(is_declaration_file(Path::new("Panel.stories.d.ts")));
    assert!(!is_declaration_file(Path::new("Panel.stories.ts")));
    let target = super::super::super::shared::resolve_target_with_config(
        Path::new("src/Panel.stories.ts"),
        Some(&root),
        None,
        None,
    )
    .unwrap();
    let config = target.config(None).unwrap();
    let collector = StorybookCollector::for_target(&target, &config).unwrap();
    assert_eq!(collector.configs().len(), 1);
}

#[test]
fn storybook_preview_order_annotations_and_segment_globs_match_storybook() {
    let active_preview = run_storybook(
        "storybook-preview-order",
        ".storybook/preview.js",
        &["parameters"],
    );
    assert_eq!(active_preview["anyDead"], false, "{active_preview}");
    assert_eq!(
        active_preview["results"][0]["reason"], "storybook-preview",
        "{active_preview}"
    );
    let shadowed_preview = run_storybook(
        "storybook-preview-order",
        ".storybook/preview.ts",
        &["parameters"],
    );
    assert_eq!(shadowed_preview["anyDead"], true, "{shadowed_preview}");
    assert!(shadowed_preview["results"][0].get("reason").is_none());

    let annotations = run_storybook(
        "storybook-preview-annotations",
        ".storybook/preview.ts",
        &[
            "beforeAll",
            "runStep",
            "afterEach",
            "testingLibraryRender",
            "play",
        ],
    );
    assert_eq!(annotations["anyDead"], true, "{annotations}");
    let rows = annotations["results"].as_array().unwrap();
    for (index, expected) in [
        (0, Some("storybook-preview")),
        (1, Some("storybook-preview")),
        (2, Some("storybook-preview")),
        (3, Some("storybook-preview")),
        (4, None),
    ] {
        assert_eq!(rows[index]["reason"].as_str(), expected, "{annotations}");
    }

    let direct = run_storybook("storybook-glob-segment", "src/Direct.stories.ts", &[]);
    assert_eq!(direct["anyDead"], false, "{direct}");
    let nested = run_storybook("storybook-glob-segment", "src/nested/Panel.stories.ts", &[]);
    assert_eq!(nested["anyDead"], true, "{nested}");
    for row in nested["results"].as_array().unwrap() {
        assert!(row.get("reason").is_none(), "{nested}");
    }
}
