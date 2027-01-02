//! Which bundled rules skill covers a `check` rule, so a finding can point an agent at it.
//!
//! This is the single owner of the rule-to-skill link. A rule maps to a skill only when that
//! skill's text clearly covers the rule; every other rule stays unmapped and `check` prints no
//! pointer for it. A rule resolves through `RULE_SKILLS` first (explicit rule ids), then through
//! `GROUP_SKILLS` (its group in [`super::rule_groups`], itself an explicit rule-id registry).
//! `rule_skills_tests.rs` checks every skill name is bundled and every listed rule id exists.
use super::rule_groups::{rule_group, RuleGroup};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Rules that name their skill one by one, checked before their group.
pub(super) const RULE_SKILLS: &[(&str, &[&str])] = &[
    (
        "dependency-rules",
        &[
            "dependabot-cooldown-policy",
            "dependency-license-policy",
            "lockfile-allowlist",
            "package-json-export-target-prefix",
            "package-json-no-exact-versions",
            "package-json-registry-only",
            "package-json-required-fields",
            "pnpm-overrides-ban",
            "pnpm-release-age-policy",
            "production-dependency-declarations",
        ],
    ),
    ("integrations-rules", &["no-fresh-idempotency-key-in-retry"]),
    (
        "queue-rules",
        &[
            "no-single-enqueue-in-loop",
            "queue-no-enqueue-in-transaction",
            "queue-rate-limit-error-delay",
        ],
    ),
    (
        "react-rules",
        &[
            "nextjs-no-api-routes",
            "nextjs-no-caching",
            "nextjs-no-interrupt-below-loading",
            "nextjs-redirect-destinations",
            "react-no-nested-buttons-and-links",
            "react-no-shared-pending-id",
            "server-route-client-boundary",
        ],
    ),
    ("security-rules", &["csp-allowed-origins"]),
];

/// Groups whose every rule is covered by one skill.
pub(super) const GROUP_SKILLS: &[(&str, RuleGroup)] = &[
    ("github-actions-rules", RuleGroup::GithubActions),
    ("infra-rules", RuleGroup::Shell),
    ("infra-rules", RuleGroup::Terraform),
    ("playwright-rules", RuleGroup::Playwright),
    ("postgresql-rules", RuleGroup::Postgres),
    ("rust-rules", RuleGroup::Rust),
    ("testing-rules", RuleGroup::Testing),
];

/// The bundled skill that covers `rule_id`, if one clearly does.
pub fn rule_skill(rule_id: &str) -> Option<&'static str> {
    RULE_SKILLS
        .iter()
        .find(|(_, rules)| rules.contains(&rule_id))
        .map(|(skill, _)| *skill)
        .or_else(|| {
            let group = rule_group(rule_id)?;
            GROUP_SKILLS
                .iter()
                .find(|(_, candidate)| *candidate == group)
                .map(|(skill, _)| *skill)
        })
}

/// A skill that covers some of a report's findings, and which rules of the report it covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillPointer {
    pub name: String,
    pub rules: Vec<String>,
}

/// One pointer per skill covering any of `rule_ids`, sorted by skill name, rule ids sorted and
/// de-duplicated. Empty when no rule maps.
pub fn skill_pointers<'a>(rule_ids: impl IntoIterator<Item = &'a str>) -> Vec<SkillPointer> {
    let mut by_skill: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for rule in rule_ids {
        if let Some(skill) = rule_skill(rule) {
            by_skill.entry(skill).or_default().insert(rule);
        }
    }
    by_skill
        .into_iter()
        .map(|(name, rules)| SkillPointer {
            name: name.to_owned(),
            rules: rules.into_iter().map(str::to_owned).collect(),
        })
        .collect()
}

#[cfg(test)]
#[path = "rule_skills_tests.rs"]
mod tests;
