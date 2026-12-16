use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use serde_yaml::Value;
use std::path::Path;
pub mod presets;
mod references;
use references::reference_exists;
pub const RULE_ID: &str = "config-path-references";
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub files: Vec<String>,
    pub keys: Vec<String>,
    pub base_dir: BaseDir,
    pub allow_globs: bool,
    pub presets: Vec<String>,
}

#[derive(Clone, Copy, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BaseDir {
    #[default]
    ConfigFile,
    Root,
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        let unknown: Vec<_> = self
            .presets
            .iter()
            .filter(|preset| !presets::is_supported_preset(preset))
            .collect();
        if unknown.is_empty() {
            return Ok(());
        }
        anyhow::bail!(
            "config-path-references: unsupported preset(s): {}; supported presets: oxlintrc, knip, dependabot, sgconfig, syncpack, coverage-rules, pnpm-workspace-filters, no-mistakes",
            unknown
                .into_iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
}

pub fn check_keys(
    root: &Path,
    path: &Path,
    rel: &str,
    opts: &Options,
    value: &Value,
    rel_files: &[String],
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    for key in &opts.keys {
        for reference in values_at_key(value, key) {
            if !reference_exists(root, path, opts, &reference, rel_files)? {
                findings.push(missing_finding(rel, &reference, key));
            }
        }
    }
    Ok(())
}
fn missing_finding(rel: &str, reference: &str, key: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: 1,
        message: format!("{rel}: config path `{reference}` from `{key}` does not exist"),
        import: None,
        target: Some(reference.to_string()),
    }
}

fn values_at_key(value: &Value, key: &str) -> Vec<String> {
    let Some(value) = key
        .split('.')
        .try_fold(value, |current, part| current.get(part))
    else {
        return Vec::new();
    };
    match value {
        Value::String(value) => vec![value.clone()],
        Value::Sequence(values) => values
            .iter()
            .filter_map(|value| value.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
