//! Every option mapping shown in the documentation must reject an unknown key.
use crate::codebase::rules::validate_rule_options;
use crate::codebase::rules::REQUIRE_STORYBOOK_STORIES;
use crate::codebase::ts_source::discover_visible_paths;
use crate::config::v2::schema::RuleScope;
use crate::config::v2::NoMistakesConfig;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;
use std::path::Path;

const BOGUS: &str = "notAnOption";
/// Mappings whose keys are names from the checked files, not option names.
const NAMED_BY_THE_USER: &[&str] = &[
    "github-actions-action-input-policy.actions[].require",
    "github-actions-env-policy.required",
    "vitest-project-policy.required",
];
/// Checked by `validate_rule_options_for_session`, which reads the workspace packages.
const CHECKED_WITH_THE_WORKSPACE: &str = "no-cross-package-relative-imports.allow[]";

fn yaml_examples(page: &str) -> Vec<Value> {
    page.split("```yaml\n")
        .skip(1)
        .filter_map(|rest| serde_yaml::from_str(rest.split("\n```").next()?).ok())
        .collect()
}

/// Every nested mapping as its path without list positions, with a bogus key added.
fn with_bogus_keys(value: &Value, path: &str) -> Vec<(String, Value)> {
    let mut variants = Vec::new();
    match value {
        Value::Mapping(map) => {
            let mut extended = map.clone();
            extended.insert(BOGUS.into(), true.into());
            variants.push((path.to_string(), Value::Mapping(extended)));
            for (key, child) in map {
                let name = key.as_str().unwrap_or("?");
                for (at, changed) in with_bogus_keys(child, &format!("{path}.{name}")) {
                    let mut copy = map.clone();
                    copy.insert(key.clone(), changed);
                    variants.push((at, Value::Mapping(copy)));
                }
            }
        }
        Value::Sequence(items) => {
            for (index, child) in items.iter().enumerate() {
                for (at, changed) in with_bogus_keys(child, &format!("{path}[]")) {
                    let mut copy = items.clone();
                    copy[index] = changed;
                    variants.push((at, Value::Sequence(copy)));
                }
            }
        }
        _ => {}
    }
    variants
}

fn accepted(rule: &str, options: Value) -> bool {
    let mut entry = Mapping::new();
    entry.insert("rule".into(), rule.into());
    entry.insert("options".into(), options);
    let mut document = Mapping::new();
    document.insert("rules".into(), Value::Sequence(vec![entry.into()]));
    serde_yaml::from_value::<NoMistakesConfig>(document.into()).is_ok_and(|mut config| {
        // The Storybook rule needs one project; every other rule runs anywhere.
        if rule == REQUIRE_STORYBOOK_STORIES {
            config.projects.insert("web".into(), Default::default());
            config.rules[0].projects = vec!["web".into()];
        } else {
            config.rules[0].scope = Some(RuleScope::Repository);
        }
        validate_rule_options(Path::new("/"), Path::new("/c.yml"), &config, &|_| None).is_ok()
    })
}

#[test]
fn documented_option_mappings_reject_unknown_keys() {
    let references = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/no-mistakes/skills");
    let mut pages = discover_visible_paths(&references);
    pages.retain(|page| page.extension().is_some_and(|extension| extension == "md"));
    let mut rejected = BTreeSet::new();
    let mut ignored = BTreeSet::new();
    for page in pages {
        for example in yaml_examples(&std::fs::read_to_string(page).unwrap()) {
            let rules = example.get("rules").and_then(Value::as_sequence);
            for entry in rules.into_iter().flatten() {
                let Some(rule) = no_mistakes_rule_kernel::config::rules::RuleDef::raw_id(|key| {
                    entry.get(key)?.as_str()
                }) else {
                    continue;
                };
                let Some(options) = entry.get("options") else {
                    continue;
                };
                if !accepted(rule, options.clone()) {
                    continue;
                }
                for (path, changed) in with_bogus_keys(options, rule) {
                    if NAMED_BY_THE_USER.contains(&path.as_str())
                        || path == CHECKED_WITH_THE_WORKSPACE
                    {
                        continue;
                    }
                    if accepted(rule, changed) {
                        ignored.insert(path);
                    } else {
                        rejected.insert(path);
                    }
                }
            }
        }
    }
    assert!(rejected.len() > 200, "only {} mappings", rejected.len());
    assert!(ignored.is_empty(), "accepted an unknown key: {ignored:#?}");
}
