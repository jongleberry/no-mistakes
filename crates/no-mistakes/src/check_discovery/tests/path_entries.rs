#![cfg(unix)]

use super::*;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn rules_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/finite-set-consistency")
            .join(name),
    )
}

#[cfg(unix)]
#[test]
fn automatic_check_views_keep_directory_target_symlinks_only_in_inventory() {
    let root = rules_fixture("path-regex-directory-symlink");
    let link = root.join("alpha");
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);

    assert!(sources.inventory().paths().contains(&link));
    let classification = sources
        .inventory()
        .classification_for_path(&link)
        .expect("directory-target symlink is classified");
    assert!(classification.is_lexical_symlink());
    assert!(classification.is_lexical_file() || classification.is_lexical_symlink());
    assert!(!classification.target_is_file());

    let views = discover_check_file_views_from_snapshot(
        &root,
        &NoMistakesConfig::default(),
        &[],
        false,
        &snapshot,
    );
    assert!(!views.filesystem.contains(&link));
    assert!(!views.graph.contains(&link));
}

#[cfg(unix)]
#[test]
fn discovery_does_not_walk_through_directory_target_skill_links() {
    let root = rules_fixture("path-regex-skill-symlinks");
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let inventory = sources.inventory();
    let link = root.join(".claude/skills/agent-workflow");
    let through_link = root.join(".claude/skills/agent-workflow/SKILL.md");
    let real_skill = root.join(".agents/skills/agent-workflow/SKILL.md");

    assert!(inventory.paths().contains(&link));
    assert!(inventory.paths().contains(&real_skill));
    assert!(
        !inventory.paths().contains(&through_link),
        "walkers must not descend a directory-target symlink as a tree"
    );
}

fn check_discovery_fixture(path: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(path)
            .join("fixture"),
    )
}

/// A repository-relative path entry skips the directory even when a nested
/// project root re-admits its files into the view: the entry keeps its
/// repository anchor instead of being compared component by component.
#[test]
fn path_entry_skips_directory_under_nested_project_root() {
    let root = check_discovery_fixture("check-discovery/unique-exports-under-skipped-root");
    let config = load_config(&root);

    for entries in [
        vec!["fixtures/app/generated".to_string()],
        vec!["generated".to_string()],
    ] {
        let views = discover_check_file_views(&root, &config, &entries, true);
        assert!(
            views
                .filesystem
                .iter()
                .any(|path| path.ends_with("fixtures/app/src/index.ts")),
            "{entries:?} keeps the project sources"
        );
        assert!(
            !views
                .filesystem
                .iter()
                .any(|path| path.ends_with("fixtures/app/generated/skipped.ts")),
            "{entries:?} skips the generated directory"
        );
        // The graph view keeps configured-skip files on purpose.
        assert!(
            views
                .graph
                .iter()
                .any(|path| path.ends_with("fixtures/app/generated/skipped.ts")),
            "{entries:?} graph view keeps the skipped file"
        );
    }
}

/// A path entry matches exactly its directory: `web/gen` skips neither
/// `web/generated` nor `other/web/gen`, with or without a trailing slash.
#[test]
fn path_entry_matches_exactly_its_directory() {
    let raw_root = check_discovery_fixture("check-discovery/skip-path-entries");
    let (_git_case, git_root) = materialized_git_case("check-discovery/skip-path-entries");
    for root in [raw_root, git_root] {
        assert_path_entry_matches_exactly_its_directory(&root);
    }
}

fn assert_path_entry_matches_exactly_its_directory(root: &Path) {
    let config = load_config(root);

    for entry in ["web/gen", "web/gen/"] {
        let entries = vec![entry.to_string()];
        let views = discover_check_file_views(root, &config, &entries, false);
        let has = |rel: &str| views.filesystem.iter().any(|path| path == &root.join(rel));
        assert!(!has("web/gen/c.ts"), "{entry} skips its own directory");
        assert!(has("web/generated/c.ts"), "{entry} ignores web/generated");
        assert!(has("other/web/gen/c.ts"), "{entry} ignores other/web/gen");
        assert!(has("src/a.ts"), "{entry} keeps unrelated sources");
    }
}
