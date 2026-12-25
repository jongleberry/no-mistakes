use super::*;

fn cooldowns(file: &str) -> Option<Vec<policy::CooldownPolicy>> {
    let root = fixture("cooldown-shapes");
    let path = root.join(file);
    let paths = [path.clone()];
    let sources = crate::codebase::rules::source_store_for_files(&paths);
    inputs::cooldown(&sources, &path).unwrap()
}

#[test]
fn absent_dependabot_updates_and_cooldown_have_distinct_meanings() {
    let root = fixture("cooldown-shapes");
    let paths = [root.join("no-updates.yml"), root.join("no-cooldown.yml")];
    let sources = crate::codebase::rules::source_store_for_files(&paths);
    assert!(inputs::cooldown(&sources, &paths[0]).unwrap().is_none());
    // An npm update with no cooldown is present, with an empty exclusion list.
    let policies = inputs::cooldown(&sources, &paths[1]).unwrap().unwrap();
    assert_eq!(policies.len(), 1);
    assert!(policies[0].entries.is_empty());
    assert_eq!(sources.physical_read_count(), 2);
}

#[test]
fn dependabot_directories_covering_root_are_read() {
    for file in [
        "directories-root.yml",
        "directories-glob.yml",
        "directories-star.yml",
        "directories-star-bare.yml",
        "directories-question.yml",
        "directories-class.yml",
    ] {
        let policies = cooldowns(file).unwrap_or_else(|| panic!("{file} must cover the root"));
        assert_eq!(policies.len(), 1, "{file}");
        assert_eq!(policies[0].entries.len(), 1, "{file}");
    }
    assert!(cooldowns("directories-nonroot.yml").is_none());
    assert!(cooldowns("directory-glob.yml").is_none());
}

#[test]
fn every_dependabot_npm_entry_covering_root_is_read() {
    let policies = cooldowns("directories-multiple.yml").unwrap();
    assert_eq!(policies.len(), 2);
    assert_eq!(policies[0].update_index, 0);
    assert_eq!(policies[1].update_index, 1);
    assert_eq!(policies[0].entries.len(), 1);
    assert_eq!(policies[1].entries.len(), 1);
}

#[test]
fn dependabot_cooldown_merge_keys_are_expanded() {
    let policies = cooldowns("merge-key.yml").unwrap();
    assert_eq!(policies.len(), 1);
    assert_eq!(policies[0].entries.len(), 1);
    match &policies[0].entries[0] {
        policy::CooldownEntry::Pattern(pattern) => assert_eq!(pattern, "acme-lib"),
        policy::CooldownEntry::Other => panic!("merge key cooldown must be a pattern"),
    }
}

#[test]
fn dependabot_entries_with_zero_pull_request_limit_are_skipped() {
    assert!(cooldowns("pr-limit-zero.yml").is_none());
    let policies = cooldowns("pr-limit-nonzero.yml").unwrap();
    assert_eq!(policies.len(), 1);
    assert_eq!(policies[0].entries.len(), 1);
}

#[test]
fn dependabot_entries_that_delay_nothing_are_skipped() {
    let policies = cooldowns("default-days-zero.yml").unwrap();
    // Two entries delay minor or patch updates. The last has no `default-days`.
    let kept: Vec<_> = policies.iter().map(|policy| policy.update_index).collect();
    assert_eq!(kept, [1, 2, 3]);
}

#[test]
fn dependabot_cooldown_include_is_read() {
    let policies = cooldowns("include.yml").unwrap();
    assert_eq!(policies.len(), 1);
    assert_eq!(policies[0].include.len(), 1);
    match &policies[0].include[0] {
        policy::CooldownEntry::Pattern(pattern) => assert_eq!(pattern, "demo-third-party"),
        policy::CooldownEntry::Other => panic!("include entry must be a pattern"),
    }
}

#[test]
fn dependabot_recursive_glob_matches_repository_root() {
    let glob = no_mistakes_rule_kernel::validate_options::repository_glob("**/*").unwrap();
    assert!(glob.compile_matcher().is_match("."));
}
