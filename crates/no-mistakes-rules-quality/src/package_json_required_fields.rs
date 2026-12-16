use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "package-json-required-fields";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub private: Option<bool>,
    #[serde(rename = "type")]
    pub type_value: Option<String>,
    pub license: Option<String>,
    pub require_scoped_name: bool,
    pub unscoped_name_exceptions: Vec<String>,
    pub main_when_file_exists: Option<String>,
}

impl Options {
    pub fn has_requirements(&self) -> bool {
        !(self.private.is_none()
            && self.type_value.is_none()
            && self.license.is_none()
            && !self.require_scoped_name
            && self.main_when_file_exists.is_none())
    }
}

pub fn check_package(
    rel: &str,
    path: &Path,
    files: &[PathBuf],
    opts: &Options,
    json: &Value,
    audit: Option<&no_mistakes_rule_kernel::allow_usage::AllowUsage>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let name = json.get("name").and_then(Value::as_str).unwrap_or("");
    let raw_name = opts.require_scoped_name && !name.starts_with('@');
    let matches = opts
        .unscoped_name_exceptions
        .iter()
        .map(|exception| exception == name);
    let suppressed = if raw_name {
        if let Some(audit) = audit {
            audit.suppress(matches)
        } else {
            matches.into_iter().any(|matched| matched)
        }
    } else {
        false
    };
    if raw_name && !suppressed {
        findings.push(finding(
            rel,
            format!("{rel}: package name \"{name}\" must be scoped (start with @)."),
            "name",
        ));
    }
    if let Some(expected) = opts.private {
        if json.get("private").and_then(Value::as_bool) != Some(expected) {
            findings.push(finding(
                rel,
                format!("{rel}: must declare \"private\": {expected}."),
                "private",
            ));
        }
    }
    if let Some(expected) = &opts.type_value {
        if json.get("type").and_then(Value::as_str) != Some(expected.as_str()) {
            findings.push(finding(
                rel,
                format!("{rel}: must declare \"type\": \"{expected}\"."),
                "type",
            ));
        }
    }
    if let Some(expected) = &opts.license {
        if json.get("license").and_then(Value::as_str) != Some(expected.as_str()) {
            findings.push(finding(
                rel,
                format!("{rel}: must declare \"license\": \"{expected}\"."),
                "license",
            ));
        }
    }
    if let Some(main_file) = &opts.main_when_file_exists {
        if sibling_exists(files, path, main_file)
            && json.get("main").and_then(Value::as_str) != Some(main_file.as_str())
        {
            findings.push(finding(
                rel,
                format!(
                    "{rel}: must declare \"main\": \"{main_file}\" because {main_file} exists in the package directory."
                ),
                "main",
            ));
        }
    }
    findings
}

fn sibling_exists(files: &[PathBuf], package_json: &Path, name: &str) -> bool {
    package_json
        .parent()
        .is_some_and(|dir| files.iter().any(|path| path == &dir.join(name)))
}

pub fn finding(rel: &str, message: String, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: 1,
        message,
        import: None,
        target: Some(target.to_string()),
    }
}

#[cfg(test)]
mod tests;
