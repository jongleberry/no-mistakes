use super::host::ActionsRuleHost;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{invalid_utf8, read_failure, unanalyzable_source};
use rayon::prelude::*;
use serde_yaml::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub mod env_policy;
pub mod no_poll_wait_job;
pub mod policy_runner;
pub mod pr_diff_range;
#[cfg(test)]
mod tests;

/// `Some(true)` is an action file. `Some(false)` is a workflow. `None` is ignored.
pub fn gha_kind(rel: &str) -> Option<bool> {
    let yaml = rel.ends_with(".yml") || rel.ends_with(".yaml");
    if !yaml {
        return None;
    }
    // GitHub only runs a workflow file directly under `.github/workflows/`.
    if let Some(name) = rel.strip_prefix(".github/workflows/") {
        if !name.is_empty() && !name.contains('/') {
            return Some(false);
        }
        return None;
    }
    if rel.starts_with(".github/actions/")
        && (rel.ends_with("/action.yml") || rel.ends_with("/action.yaml"))
    {
        return Some(true);
    }
    None
}

pub fn read_workflow_source(
    host: &impl ActionsRuleHost,
    path: &Path,
    rule_id: &str,
) -> Result<Arc<str>, Box<RuleFinding>> {
    host.read_source_path(path)
        .map_err(|error| Box::new(read_failure(host.root(), path, rule_id, &error)))
}

pub fn parse_yaml(
    host: &impl ActionsRuleHost,
    path: &Path,
    source: &str,
    rule_id: &str,
    trim_bom: bool,
) -> Result<Arc<Value>, Box<RuleFinding>> {
    host.parse_loaded_yaml(path, source, trim_bom)
        .map_err(|error| {
            let mut finding = unanalyzable_source(
                host.root(),
                path,
                rule_id,
                format_args!("YAML could not be parsed ({error})"),
            );
            finding.line = error.line;
            Box::new(finding)
        })
}

pub fn scan_yaml_files(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    rule_id: &str,
    select: &(dyn Fn(&str) -> Option<bool> + Sync),
    judge: &(dyn Fn(&str, &str, &Value, bool) -> Vec<RuleFinding> + Sync),
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let root = host.root();
    let chunks: Vec<_> = files
        .par_iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            let action = select(&rel)?;
            Some(
                read_workflow_source(host, path, rule_id).and_then(|source| {
                    parse_yaml(host, path, &source, rule_id, true).map(|value| {
                        judge(&rel, source.trim_start_matches('\u{feff}'), &value, action)
                    })
                }),
            )
        })
        .collect();
    let mut findings = Vec::new();
    let mut input_failures = Vec::new();
    for chunk in chunks {
        match chunk {
            Ok(rows) => findings.extend(rows),
            Err(finding) => input_failures.push(*finding),
        }
    }
    (findings, input_failures)
}

/// Recover only directive bytes after a failed read; never analyze lossy workflow YAML.
pub fn unreadable_finding(
    host: &impl ActionsRuleHost,
    error: &std::io::Error,
    defer_suppression: bool,
    finding: impl FnOnce(usize) -> RuleFinding,
) -> Option<RuleFinding> {
    let invalid_utf8 = invalid_utf8(error);
    let line = invalid_utf8.map_or(1, |error| {
        error.as_bytes()[..error.utf8_error().valid_up_to()]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            + 1
    });
    let mut findings = vec![finding(line)];
    if let Some(error) = invalid_utf8.filter(|_| !defer_suppression) {
        host.suppress_with_source(&mut findings, &String::from_utf8_lossy(error.as_bytes()));
    }
    findings.pop()
}
