use super::*;

#[test]
fn bun_selector_preserves_matching_broad_runs_in_combined_config() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-no-unmocked-dynamic-imports/fixture/bun-overlap"),
    );
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    for (name, other) in [
        ("broad.yml", true),
        ("project.yml", true),
        ("outside.yml", false),
    ] {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(name))).unwrap();
        let prepared = prepared::prepare_inner(&root, &config, &files, &sources, None).unwrap();
        assert!(prepared.test_filter().is_match("shared.test.ts"));
        assert_eq!(
            prepared.runner_ownership("shared.test.ts"),
            (true, other),
            "{name}"
        );
    }
}
