//! `github-actions-no-insta-snapshot-updates` evaluation on caller-provided
//! workflow YAML and shell text.

use crate::download_integrity::gha_kind;
use crate::env_policy::lines::{locate, parse, Seg};
use crate::env_policy::{scalar_text, shape_detail, visit_workflow_scopes, ScopeEvent};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::{Mapping, Value};

pub mod run;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES as RULE_ID;
pub const NAME: &str = "INSTA_UPDATE";
const UNANALYZABLE_TARGET: &str = "unanalyzable";

pub fn check_workflow(rel: &str, source: &str, value: &Value) -> Vec<RuleFinding> {
    let locations = parse(source);
    let mut findings = Vec::new();
    visit_workflow_scopes(value, &mut |event| match event {
        ScopeEvent::Mapping { owner, path, scope } => {
            check_scope(rel, locations.as_ref(), owner, path, scope, &mut findings);
            run::check(
                rel,
                locations.as_ref(),
                value,
                owner,
                path,
                scope,
                &mut findings,
            );
        }
        ScopeEvent::Unanalyzable {
            path, description, ..
        } => {
            findings.push(finding(
                rel,
                locate(locations.as_ref(), path),
                UNANALYZABLE_TARGET,
                format!(
                    "{description}, so `{NAME}` settings cannot be checked statically. Write literal workflow mappings and step sequences so the rule can verify them, or suppress this line."
                ),
            ));
        }
    });
    findings
}

fn check_scope(
    relative: &str,
    locations: Option<&Document>,
    owner: &Mapping,
    path: &[Seg],
    scope: &str,
    findings: &mut Vec<RuleFinding>,
) {
    let Some(raw_env) = owner.get("env") else {
        return;
    };
    if raw_env.is_null() {
        return;
    }
    let Some(env) = raw_env.as_mapping() else {
        let mut at = path.to_vec();
        at.push(Seg::Key("env".into()));
        let detail = shape_detail(raw_env, "a non-mapping value");
        findings.push(finding(
            relative,
            locate(locations, &at),
            UNANALYZABLE_TARGET,
            format!(
                "{scope} sets `env` to `{detail}`, which cannot be checked statically for `{NAME}`. Write a literal `env:` mapping so the rule can verify it, or suppress this line."
            ),
        ));
        return;
    };
    if env.contains_key("<<") {
        let mut at = path.to_vec();
        at.extend([Seg::Key("env".into()), Seg::Key("<<".into())]);
        findings.push(finding(
            relative,
            locate(locations, &at),
            UNANALYZABLE_TARGET,
            format!(
                "{scope} `env` uses YAML merge key `<<`, which cannot be checked statically for `{NAME}`. Write literal `env:` entries so the rule can verify them, or suppress this line."
            ),
        ));
    }
    let Some(value) = env.get(NAME) else {
        return;
    };
    let mut at = path.to_vec();
    at.extend([Seg::Key("env".into()), Seg::Key(NAME.into())]);
    let line = locate(locations, &at);
    match scalar_text(value) {
        None => findings.push(finding(
            relative,
            line,
            UNANALYZABLE_TARGET,
            format!(
                "{scope} sets `{NAME}` to a non-scalar value, which cannot be checked statically. Set `{NAME}` to a literal string such as `\"no\"`, or suppress this line."
            ),
        )),
        Some(mode) if mode.contains("${{") => findings.push(finding(
            relative,
            line,
            UNANALYZABLE_TARGET,
            format!(
                "{scope} sets `{NAME}` to the expression `{mode}`, which cannot be checked statically. Set `{NAME}` to a literal value such as `\"no\"`, or suppress this line."
            ),
        )),
        Some(mode) if matches!(mode.as_str(), "always" | "1" | "force" | "unseen") => {
            findings.push(finding(
                relative,
                line,
                NAME,
                format!(
                    "{scope} sets `{NAME}` to `{mode}`, which can accept snapshots during CI. Set `{NAME}` to `\"no\"` in CI. Review and commit deliberate snapshot changes separately."
                ),
            ));
        }
        Some(_) => {}
    }
}

fn finding(relative: &str, line: usize, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file: relative.into(),
        line,
        message,
        import: None,
        target: Some(target.into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

pub fn is_workflow_file(rel: &str) -> bool {
    gha_kind(rel) == Some(false)
}

#[cfg(test)]
mod tests;
