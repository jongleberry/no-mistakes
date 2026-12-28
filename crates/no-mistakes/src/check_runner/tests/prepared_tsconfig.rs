use super::*;
use std::path::Path;
use std::process::Command;

fn initialize_git(root: &Path) {
    for args in [
        &["init", "-q", "--initial-branch=main"][..],
        &["add", "."][..],
    ] {
        let output = Command::new("git")
            .args(args)
            .current_dir(root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn aggregate_storybook_resolves_visible_package_tsconfigs_independently() {
    let dir = crate::test_support::materialize_gitignore_fixture("storybook-project-tsconfigs");
    initialize_git(dir.path());

    let results = run_all(dir.path().to_path_buf(), None, None).unwrap();
    let storybook = results
        .rules
        .iter()
        .filter(|finding| finding.rule == no_mistakes::codebase::rules::REQUIRE_STORYBOOK_STORIES)
        .collect::<Vec<_>>();

    assert_eq!(storybook.len(), 1, "{storybook:#?}");
    assert_eq!(storybook[0].file, "packages/ignored/src/Button.tsx");
    assert_eq!(
        storybook[0].target.as_deref(),
        Some("src/Button.tsx#Button")
    );
}

#[test]
fn aggregate_storybook_resolves_package_local_story_and_reexport_aliases() {
    let dir = crate::test_support::materialize_gitignore_fixture("storybook-workspace-alias");
    initialize_git(dir.path());

    let results = run_all(dir.path().to_path_buf(), None, None).unwrap();
    let storybook = results
        .rules
        .iter()
        .filter(|finding| finding.rule == no_mistakes::codebase::rules::REQUIRE_STORYBOOK_STORIES)
        .collect::<Vec<_>>();

    assert!(storybook.is_empty(), "{storybook:#?}");
}

#[test]
fn aggregate_integration_resolves_a_configured_package_runner_alias() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/tsconfig/framework-project-alias");

    let results = run_all(root, None, None).unwrap();

    assert!(
        results.integration.iter().any(|finding| {
            finding.file == "apps/web/tests/value.impact.ts" && finding.framework == "vitest"
        }),
        "{:#?}",
        results.integration
    );
}
