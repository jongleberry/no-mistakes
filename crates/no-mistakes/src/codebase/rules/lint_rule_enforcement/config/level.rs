use super::StaticConfig;
use anyhow::{bail, Context, Result};
use serde_json::Value;

/// What one entry of a lint `rules` map proves about its rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::codebase::rules::lint_rule_enforcement) enum Level {
    Error,
    DisabledGlobal(String),
    Lower,
    UnsupportedGlob(String),
    /// Options can narrow a rule, so its ban is not proven at any severity.
    Options,
}

pub(in crate::codebase::rules::lint_rule_enforcement) enum Shortfall {
    UnsupportedGlob(String),
    DisabledGlobal(String),
    Other(&'static str),
}

impl Shortfall {
    pub(in crate::codebase::rules::lint_rule_enforcement) fn message(
        &self,
        id: &str,
        config_file: &str,
    ) -> String {
        let reason = match self {
            Self::UnsupportedGlob(pattern) => {
                let advice = if pattern.contains('{') && pattern.contains('}') {
                    r#"Split the alternatives into separate supported globs such as ["*.js", "*.ts"]."#
                } else {
                    "Use a supported glob or move the rule outside this override."
                };
                format!("an override setting this rule uses unsupported file glob `{pattern}` in {config_file}. {advice}")
            }
            Self::DisabledGlobal(name) => format!("global `{name}` is off, which can hide violations. Restore the global in {config_file}."),
            Self::Other(detail) => format!("{detail}. Enable it at error for this file in {config_file} and remove any suppression."),
        };
        format!("Required lint rule `{id}` is unproven: {reason}")
    }
}

impl Level {
    /// Why this level does not prove the rule, or `None` when it does.
    pub(in crate::codebase::rules::lint_rule_enforcement) fn shortfall(self) -> Option<Shortfall> {
        match self {
            Self::Error => None,
            Self::DisabledGlobal(name) => Some(Shortfall::DisabledGlobal(name)),
            Self::UnsupportedGlob(pattern) => Some(Shortfall::UnsupportedGlob(pattern)),
            Self::Lower => Some(Shortfall::Other("the rule is not enabled at error for this file")),
            Self::Options => {
                Some(Shortfall::Other("the rule is set with options, which may narrow it; set it to `error` without options"))
            }
        }
    }
}

pub(super) fn parse(value: &Value, flat: bool) -> Result<Level> {
    let (severity, options) = match value.as_array() {
        Some(values) => (
            values.first().context("empty rule configuration")?,
            values.len() > 1,
        ),
        None => (value, false),
    };
    let level = match (severity.as_str(), severity.as_f64()) {
        (Some("error"), _) | (None, Some(2.0)) => Level::Error,
        (Some("deny"), _) if !flat => Level::Error,
        (Some("allow"), _) if !flat => Level::Lower,
        (Some("off" | "warn"), _) | (None, Some(0.0 | 1.0)) => Level::Lower,
        _ => bail!("unsupported lint severity"),
    };
    Ok(if options { Level::Options } else { level })
}

impl StaticConfig {
    /// The level that applies to `file` among the layers that match it.
    pub(super) fn effective(&self, file: &str, rule: &str) -> Level {
        let mut levels = self
            .levels
            .iter()
            .rev()
            .filter(|layer| layer.matches(file, false))
            .filter_map(|layer| layer.rules.get(rule).cloned());
        let last = levels.next().unwrap_or(Level::Lower);
        // ESLint keeps the options of an earlier entry when a later one sets
        // only the severity.
        if last == Level::Error && levels.any(|level| level == Level::Options) {
            return Level::Options;
        }
        last
    }
}
