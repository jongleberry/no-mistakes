use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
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
    (value, key_line): (&Value, KeyLine<'_>),
    rel_files: &[String],
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    for key in &opts.keys {
        let at = key.split('.').fold(ConfigPath::default(), ConfigPath::key);
        for (index, reference) in values_at_key(value, key) {
            if !reference_exists(root, path, opts, &reference, rel_files)? {
                let line = key_line(&at.clone().index(index)).unwrap_or(1);
                findings.push(missing_finding((rel, line), &reference, key));
            }
        }
    }
    Ok(())
}

/// The line of a key or item in the config file under check, when it is known.
pub type KeyLine<'a> = &'a dyn Fn(&ConfigPath) -> Option<usize>;

fn missing_finding((rel, line): (&str, usize), reference: &str, key: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line,
        message: format!("{rel}: config path `{reference}` from `{key}` does not exist; correct the path, or remove the entry if the file is gone for good"),
        import: None,
        target: Some(reference.to_string()),
    }
}

fn values_at_key(value: &Value, key: &str) -> Vec<(usize, String)> {
    let Some(value) = key
        .split('.')
        .try_fold(value, |current, part| current.get(part))
    else {
        return Vec::new();
    };
    match value {
        Value::String(value) => vec![(0, value.clone())],
        Value::Sequence(values) => values
            .iter()
            .enumerate()
            .filter_map(|(index, value)| Some((index, value.as_str()?.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
