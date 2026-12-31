use super::endpoints::diff_source::{diff_side_source_with_store, ConfigSource, DiffSide};
use super::reconstruction::reconstruct_diff_sources;
use super::*;

fn parse_unified_diff(diff_text: &str) -> Vec<DiffFile> {
    crate::diff_parser::parse_unified_diff_checked(diff_text).expect("invalid inline unified diff")
}

fn diff_side_source(
    candidate: &Path,
    diff_files: &[DiffFile],
    side: DiffSide,
) -> Result<Option<ConfigSource>> {
    diff_side_source_with_store(candidate, diff_files, side, None)
}

#[test]
fn reverses_positioned_hunks_against_the_on_disk_version() {
    let diff = parse_unified_diff(
        "diff --git a/.no-mistakes.yml b/.no-mistakes.yml\n--- a/.no-mistakes.yml\n+++ b/.no-mistakes.yml\n@@ -1,3 +1,3 @@\n tests:\n   vitest:\n-    configs: old.ts\n+    configs: new.ts\n",
    );
    assert_eq!(
        apply_unified_hunks("tests:\n  vitest:\n    configs: new.ts\n", &diff[0], true).unwrap(),
        "tests:\n  vitest:\n    configs: old.ts\n"
    );
}

#[test]
fn ignores_deprecated_marker_but_compares_the_selected_framework_only() {
    let mut before = NoMistakesConfig::default();
    before.test_plan.vitest.deprecated_dependencies_key = true;
    let invalidation = ConfigInvalidation {
        comparisons: vec![ConfigComparison {
            before,
            after: NoMistakesConfig::default(),
        }],
        trigger_file: PathBuf::from(".no-mistakes.yml"),
    };
    assert!(!invalidation.framework_changed(TestFramework::Vitest));
    assert!(!invalidation.framework_changed(TestFramework::Playwright));
    assert!(!invalidation.framework_changed(TestFramework::Jest));
}

#[test]
fn content_identical_rename_needs_no_hunks_to_reconstruct_its_before_side() {
    let diff = parse_unified_diff(
        "diff --git a/.no-mistakes.yml b/.no-mistakes.yaml\nsimilarity index 100%\nrename from .no-mistakes.yml\nrename to .no-mistakes.yaml\n",
    );
    assert_eq!(
        apply_unified_hunks("tests: {}\n", &diff[0], true).unwrap(),
        "tests: {}\n"
    );
}

fn copied_config_diff(root: &Path) -> DiffFile {
    let mut diff = parse_unified_diff(
        "diff --git a/config-template.yml b/.no-mistakes.yml\nsimilarity index 75%\ncopy from config-template.yml\ncopy to .no-mistakes.yml\n--- a/config-template.yml\n+++ b/.no-mistakes.yml\n@@ -1,3 +1,3 @@\n tests:\n   vitest:\n-    configs: old.ts\n+    configs: new.ts\n",
    )
    .remove(0);
    diff.path = root.join(&diff.path);
    diff.old_path = diff.old_path.map(|path| root.join(path));
    diff
}

#[test]
fn copied_config_reconstructs_from_the_after_checkout_when_the_source_also_changed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/config-copy/after");
    let diff = copied_config_diff(&root);
    let candidate = root.join(".no-mistakes.yml");

    assert!(
        diff_side_source(&candidate, std::slice::from_ref(&diff), DiffSide::Before)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        diff_side_source(&candidate, std::slice::from_ref(&diff), DiffSide::After)
            .unwrap()
            .unwrap()
            .source,
        "tests:\n  vitest:\n    configs: new.ts\n"
    );
}

#[test]
fn copied_config_reconstructs_the_after_endpoint_from_the_before_checkout() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/config-copy/before");
    let diff = copied_config_diff(&root);
    let candidate = root.join(".no-mistakes.yml");

    assert!(
        diff_side_source(&candidate, std::slice::from_ref(&diff), DiffSide::Before)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        reconstruct_diff_sources(&diff).unwrap(),
        (
            None,
            Some("tests:\n  vitest:\n    configs: new.ts\n".to_string())
        )
    );
}

#[test]
fn explicit_fragment_directory_file_is_still_a_whole_config_endpoint() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/config-fragments");
    let source = ConfigSource {
        path: root.join(".no-mistakes/tests/custom.yml"),
        source: std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap(),
    };
    let config = parse_endpoint(&root, vec![source], true).unwrap();
    assert_eq!(config.projects.len(), 2);
}

#[test]
fn ignored_fragment_documents_do_not_invalidate_configuration() {
    let root = Path::new("/repo");
    for path in [
        ".no-mistakes/rules/README.md",
        ".no-mistakes/rules/.draft.yml",
    ] {
        assert!(!automatic_input(root, &root.join(path)), "{path}");
    }
    assert!(automatic_input(
        root,
        &root.join(".no-mistakes/rule/typo.yml")
    ));
    assert!(automatic_input(
        root,
        &root.join(".no-mistakes/checks/unsupported.toml")
    ));
}

#[test]
fn every_framework_selects_its_own_plan_and_ignored_test_runner() {
    use clap::ValueEnum;
    use no_mistakes_core::tests::plan_config::{ignored_runner, test_runner};

    let config = NoMistakesConfig::default();
    for &framework in TestFramework::value_variants() {
        let name = framework.to_possible_value().unwrap();
        let runner = test_runner(framework);
        assert_eq!(runner.as_str(), name.get_name());
        let ignored = serde_json::from_value(serde_json::json!(name.get_name())).unwrap();
        assert_eq!(ignored_runner(ignored), runner);
        assert!(!semantics::framework_semantics_changed(
            &config, &config, framework
        ));
        let mut changed = config.clone();
        changed.tests.bun.configs = Some(no_mistakes_core::config::v2::schema::StringOrList::One(
            "bunfig.toml".into(),
        ));
        assert_eq!(
            semantics::framework_semantics_changed(&config, &changed, framework),
            framework == TestFramework::Bun,
        );
    }
}

#[test]
fn removed_vitest_directory_only_invalidates_vitest() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/removed-vitest-directory");
    let path = root.join(".no-mistakes.yml");
    let before = ConfigSource {
        path: path.clone(),
        source: std::fs::read_to_string(root.join("before.yml")).unwrap(),
    };
    let comparison = parse_comparison(&root, false, (vec![before], vec![])).unwrap();
    let invalidation = ConfigInvalidation {
        comparisons: vec![comparison],
        trigger_file: path,
    };
    assert!(invalidation.framework_changed(TestFramework::Vitest));
    assert!(!invalidation.framework_changed(TestFramework::Jest));
}
