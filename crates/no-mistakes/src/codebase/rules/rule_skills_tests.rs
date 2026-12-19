use super::*;
use crate::codebase::rules::rule_ids::configurable_rule_ids;
use crate::skills::skill_names;

#[test]
fn every_mapped_skill_is_bundled() {
    let bundled = skill_names();
    let names = RULE_SKILLS
        .iter()
        .map(|(skill, _)| skill)
        .chain(GROUP_SKILLS.iter().map(|(skill, _)| skill));
    for skill in names {
        assert!(bundled.contains(skill), "`{skill}` is not a bundled skill");
    }
}

#[test]
fn every_listed_rule_id_exists_and_is_listed_once() {
    let configurable: BTreeSet<&str> = configurable_rule_ids().collect();
    let mut seen = BTreeSet::new();
    for rule in RULE_SKILLS.iter().flat_map(|(_, rules)| *rules) {
        assert!(configurable.contains(rule), "unknown rule id `{rule}`");
        assert!(seen.insert(*rule), "`{rule}` is listed for two skills");
    }
}

#[test]
fn a_group_maps_to_one_skill() {
    let mut seen = BTreeSet::new();
    for (_, group) in GROUP_SKILLS {
        assert!(seen.insert(*group), "{group:?} maps to two skills");
    }
}

#[test]
fn rule_ids_win_over_their_group() {
    assert_eq!(
        rule_skill("dependabot-cooldown-policy"),
        Some("dependency-rules")
    );
    assert_eq!(
        rule_skill("github-actions-pinned-hash"),
        Some("github-actions-rules")
    );
    assert_eq!(rule_skill("postgres-no-offset"), Some("postgresql-rules"));
    assert_eq!(rule_skill("unique-exports"), None);
    assert_eq!(rule_skill("not-a-rule"), None);
}

#[test]
fn pointers_are_sorted_one_per_skill() {
    let pointers = skill_pointers([
        "postgres-no-offset",
        "rust-max-lines-per-file",
        "postgres-no-offset",
        "postgres-fk-index",
        "unique-exports",
    ]);
    assert_eq!(
        pointers,
        vec![
            SkillPointer {
                name: "postgresql-rules".into(),
                rules: vec!["postgres-fk-index".into(), "postgres-no-offset".into()],
            },
            SkillPointer {
                name: "rust-rules".into(),
                rules: vec!["rust-max-lines-per-file".into()],
            },
        ]
    );
    assert!(skill_pointers(["unique-exports"]).is_empty());
}
