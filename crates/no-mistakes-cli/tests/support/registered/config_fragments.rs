use crate::codebase::analysis_dataset::AnalysisDataset;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::discover::{
    declared_config, load_v2_config_from_source_store, load_v2_config_with_path_from_visible,
};
use crate::config::v2::load_v2_config;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/config-fragments")
        .join(name)
}

#[test]
fn config_fragments_section_files_honor_visibility_and_source_store_memoization() {
    let root = fixture("valid");
    let visible =
        [".no-mistakes.yml", ".no-mistakes/rules/nested/extra.yml"].map(|name| root.join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&visible)));
    for _ in 0..2 {
        let config = load_v2_config_from_source_store(&root, None, &visible, &sources).unwrap();
        assert_eq!(config.rules.len(), 2);
    }
    assert_eq!(sources.physical_read_count(), 2);
    let config = load_v2_config_from_source_store(&root, None, &visible[..1], &sources).unwrap();
    assert_eq!(config.rules.len(), 1);
    assert_eq!(sources.physical_read_count(), 2);
}

#[test]
fn config_fragments_explicit_fragment_path_ignores_all_other_files() {
    let root = fixture("valid");
    let explicit_root = fixture("cases");
    let path = explicit_root.join(".no-mistakes/tests/custom.yml");
    let (explicit, _) =
        load_v2_config_with_path_from_visible(&explicit_root, Some(&path), &[]).unwrap();
    assert_eq!(explicit.rules.len(), 1);
    let path = root.join(".no-mistakes/rules/nested/extra.yml");
    let root_config = root.join(".no-mistakes.yml");
    let (config, _) =
        load_v2_config_with_path_from_visible(&root, Some(&root_config), &[path]).unwrap();
    assert_eq!(config.rules.len(), 1);
}

#[test]
fn config_fragments_declared_config_preserves_root_and_sorted_fragment_order() {
    let root = fixture("names");
    let config = declared_config(&root, None).unwrap();
    assert_eq!(config["effort"], "low");
    let names: Vec<_> = config["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["root", "alpha", "beta"]);
}

#[test]
fn config_fragments_named_duplicates_only_conflict_across_documents() {
    let root = fixture("names-duplicate");
    let a = root.join(".no-mistakes/rules/a.yml");
    let b = root.join(".no-mistakes/rules/b.yml");
    // Other rules may repeat a name in one file; only shrink-only rows may not.
    assert_eq!(
        load_v2_config_with_path_from_visible(&root, None, std::slice::from_ref(&a))
            .unwrap()
            .0
            .rules
            .len(),
        2
    );
    let error = load_v2_config_with_path_from_visible(&root, None, &[a, b])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("rules/a.yml:") && error.contains("rules/b.yml:"),
        "{error}"
    );
}

#[test]
fn config_fragments_scalar_section_folders_are_rejected_and_explicit_files_remain_whole() {
    let root = fixture("scalar-section");
    let error = load_v2_config_with_path_from_visible(
        &root,
        None,
        &[root.join(".no-mistakes/effort/value.yml")],
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("unknown config section `effort`"));
    let root = fixture("cases");
    let config = declared_config(&root, Some(&root.join(".no-mistakes/tests/custom.yml"))).unwrap();
    assert_eq!(config["rules"].as_array().unwrap().len(), 1);
}

#[test]
fn config_fragments_relative_path_order_is_lexical_across_nested_folders() {
    let config = declared_config(&fixture("path-order"), None).unwrap();
    let names: Vec<_> = config["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["flat", "nested"]);
}

#[test]
fn config_fragments_hidden_organization_does_not_hide_section_files_or_unknown_sections() {
    let config = declared_config(&fixture("hidden-organization"), None).unwrap();
    assert_eq!(config["rules"][0]["name"], "hidden-group");
    let error = declared_config(&fixture("hidden-unknown"), None).unwrap_err();
    assert!(error.to_string().contains("unknown config section `rule`"));
}

#[test]
fn config_fragments_split_rules_concatenate_in_path_order() {
    let root = fixture("valid");
    let visible = [
        ".no-mistakes.yml",
        ".no-mistakes/rules/nested/extra.yml",
        ".no-mistakes/checks/a.yml",
    ]
    .map(|p| root.join(p));
    let (config, _) = load_v2_config_with_path_from_visible(&root, None, &visible).unwrap();
    assert_eq!(config.rules.len(), 2);
}

#[test]
fn config_fragments_rule_application_options_return_all_effective_applications() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/multiple-rule-application-options/fixture");
    let cfg = load_v2_config(&root, None).unwrap();

    #[derive(serde::Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct Opts {
        src_max: Option<usize>,
    }

    let opts = cfg.rule_application_options::<Opts>("rust-max-lines-per-file");
    assert_eq!(
        opts.iter().map(|opt| opt.src_max).collect::<Vec<_>>(),
        vec![Some(100), Some(80)]
    );
}

#[test]
fn config_fragments_automatic_fragments_and_explicit_root_keep_distinct_cached_configurations() {
    let root = fixture("valid");
    let dataset = AnalysisDataset::new_observed(&root, None);
    let automatic = dataset.config(None).unwrap();
    let explicit = dataset
        .config(Some(&root.join(".no-mistakes.yml")))
        .unwrap();
    assert_eq!(automatic.rules.len(), 2);
    assert_eq!(explicit.rules.len(), 1);
    assert!(!Arc::ptr_eq(&automatic, &explicit));
    assert!(Arc::ptr_eq(&automatic, &dataset.config(None).unwrap()));
    assert_eq!(dataset.sources_for(&root).physical_read_count(), 3);
}
