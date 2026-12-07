//! `github-actions-reusable-workflow-permissions` workflow permission evaluation.

use crate::download_integrity::gha_kind;
use crate::job_lines::Locations;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use serde_yaml::Value;
use std::sync::Arc;

mod grants;

pub const RULE_ID: &str = "github-actions-reusable-workflow-permissions";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {}

pub fn scan_caller_workflow<L, C>(
    rel: &str,
    caller: &Value,
    policy: Unanalyzable,
    load_locations: L,
    mut load_callee: C,
) -> AnalysisDiagnostics
where
    L: FnOnce() -> Locations,
    C: FnMut(&str) -> Result<Arc<Value>, &'static str>,
{
    let mut result = AnalysisDiagnostics::default();
    let Some(jobs) = caller.get("jobs").and_then(Value::as_mapping) else {
        return result;
    };
    let locations = load_locations();
    for (name, job) in jobs {
        let Some(name) = name.as_str() else { continue };
        let Some(target) = job
            .get("uses")
            .and_then(Value::as_str)
            .and_then(|uses| uses.strip_prefix("./").or_else(|| uses.strip_prefix("$/")))
        else {
            continue;
        };
        if gha_kind(target) != Some(false) {
            continue;
        }
        let line = locations.line(name);
        match compare(target, caller, job, &mut load_callee) {
            Ok(missing) if !missing.is_empty() => result.findings.push(finding(
                rel,
                line,
                name,
                format!(
                    "job `{name}` calls `{target}` without granting {}. Grant only the required scopes on the calling job or reduce the called workflow's request.",
                    missing.join(", ")
                ),
            )),
            Ok(_) => {}
            Err(reason) => result.unanalyzable(
                policy,
                finding(
                    rel,
                    line,
                    name,
                    format!(
                        "cannot compare permissions for job `{name}` calling `{target}` ({reason}). Use explicit permissions and a readable local workflow."
                    ),
                ),
            ),
        }
    }
    result
}

fn compare<C>(
    target: &str,
    caller: &Value,
    job: &Value,
    load_callee: &mut C,
) -> Result<Vec<String>, &'static str>
where
    C: FnMut(&str) -> Result<Arc<Value>, &'static str>,
{
    let callee = load_callee(target)?;
    let requested = grants::requests(&callee)?;
    if requested.is_empty() {
        return Ok(Vec::new());
    }
    let available = grants::effective(caller, job)?
        .ok_or("caller permissions depend on repository or event defaults")?;
    Ok(grants::missing_scopes(&available, requested))
}

fn finding(rel: &str, line: usize, job: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: rel.into(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(job.into()),
    }
}

#[cfg(test)]
mod tests;
