use super::*;

// Output cases moved to cli_mrf_snapshot_markdown_reachability. Keep scope
// internals that check JSON cannot distinguish.

#[test]
fn scope_roots_choose_the_deepest_root_and_deduplicate_exact_ties() {
    let root = Path::new("/repo");
    let mut config = config("", &[], &[]);
    config.projects.insert(
        "same-root".to_string(),
        crate::config::v2::schema::Project {
            root: Some(".".to_string()),
            ..Default::default()
        },
    );
    config.projects.insert(
        "nested".to_string(),
        crate::config::v2::schema::Project {
            root: Some("docs".to_string()),
            ..Default::default()
        },
    );
    config.rules[0].projects = vec!["same-root".to_string(), "nested".to_string()];

    let scopes = super::super::super::markdown_scope::scope_roots(root, &config, &config.rules[0]);
    assert_eq!(scopes, vec![no_mistakes_invocation::RepoPath::resolve_os_path(root, "docs"), root.to_path_buf()]);
    assert_eq!(
        no_mistakes_rules_quality::markdown_scope::scope_root_for_path(
            &scopes,
            &no_mistakes_invocation::RepoPath::resolve_os_path(root, "docs/file.md")
        ),
        Some(&no_mistakes_invocation::RepoPath::resolve_os_path(root, "docs"))
    );
}
