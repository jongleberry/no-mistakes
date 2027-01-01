//! Static resolution of a package.json `imports` map.

use super::specifier::{coverage_name, package_name};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum AliasTarget {
    Local(String),
    NodeBuiltin(String),
    Package { package: String, specifier: String },
    Unanalyzable(String),
}

#[derive(Default)]
pub(super) struct ImportAliases {
    targets: BTreeMap<String, AliasTarget>,
}

impl ImportAliases {
    pub(super) fn resolve(&self, alias: &str) -> Option<AliasTarget> {
        if let Some(target) = self.targets.get(alias) {
            return Some(target.clone());
        }
        let mut best: Option<(&str, &AliasTarget, &str)> = None;
        for (key, target) in &self.targets {
            let Some((prefix, suffix)) = key.split_once('*') else {
                continue;
            };
            if alias.len() < prefix.len() + suffix.len()
                || !alias.starts_with(prefix)
                || !alias.ends_with(suffix)
            {
                continue;
            }
            let capture = &alias[prefix.len()..alias.len() - suffix.len()];
            if best.is_none_or(|(best_key, _, _)| {
                (prefix.len(), key.len()) > (best_key.find('*').unwrap_or(0), best_key.len())
            }) {
                best = Some((key, target, capture));
            }
        }
        let (_, target, capture) = best?;
        Some(substitute(target, capture))
    }
}

pub(super) fn parse(value: &Value) -> ImportAliases {
    let mut targets = BTreeMap::new();
    let Some(Value::Object(imports)) = value.get("imports") else {
        return ImportAliases { targets };
    };
    for (alias, target) in imports {
        if alias.starts_with('#') {
            targets.insert(alias.clone(), target_value(target));
        }
    }
    ImportAliases { targets }
}

fn substitute(target: &AliasTarget, capture: &str) -> AliasTarget {
    match target {
        AliasTarget::Local(path) => classify_target(&path.replace('*', capture)),
        AliasTarget::NodeBuiltin(specifier) => classify_target(&specifier.replace('*', capture)),
        AliasTarget::Package { specifier, .. } => classify_target(&specifier.replace('*', capture)),
        AliasTarget::Unanalyzable(reason) => AliasTarget::Unanalyzable(reason.clone()),
    }
}

fn target_value(value: &Value) -> AliasTarget {
    match value {
        Value::String(target) => classify_target(target),
        Value::Object(conditions) => conditional_target(conditions),
        Value::Null => AliasTarget::Unanalyzable("the target is null".to_string()),
        _ => AliasTarget::Unanalyzable("the target is not a static string".to_string()),
    }
}

fn conditional_target(conditions: &serde_json::Map<String, Value>) -> AliasTarget {
    let mut entries = conditions
        .iter()
        .filter(|(key, _)| *key != "types" && !key.starts_with("types@"));
    let Some((first_key, first_value)) = entries.next() else {
        return AliasTarget::Unanalyzable("the target conditions are empty".to_string());
    };
    let first = target_value(first_value);
    if first_key == "default" {
        return first;
    }
    if entries.any(|(_, value)| target_value(value) != first) {
        return AliasTarget::Unanalyzable(
            "the target conditions resolve to different targets".to_string(),
        );
    }
    first
}

fn classify_target(target: &str) -> AliasTarget {
    let target = target.trim();
    if target.starts_with("./") {
        return AliasTarget::Local(target.to_string());
    }
    if target.starts_with('#') {
        return AliasTarget::Unanalyzable("the target is another imports alias".to_string());
    }
    if let Some(rest) = target.strip_prefix("node:") {
        if !rest.is_empty() {
            return AliasTarget::NodeBuiltin(target.to_string());
        }
        return AliasTarget::Unanalyzable(
            "the target is neither a local ./ path nor a package specifier".to_string(),
        );
    }
    let Some(package) = package_name(target) else {
        return AliasTarget::Unanalyzable(
            "the target is neither a local ./ path nor a package specifier".to_string(),
        );
    };
    let specifier = coverage_name(target).unwrap_or_else(|| package.clone());
    AliasTarget::Package { package, specifier }
}

pub(super) fn unanalyzable(
    root: &Path,
    path: &Path,
    package: &str,
    alias: &str,
    reason: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: super::RULE_ID.to_string(),
        file: relative_slash_path(root, path),
        line: 1,
        message: unanalyzable_message(package, alias, reason),
        import: None,
        target: Some("unanalyzable".to_string()),
    }
}

pub(super) fn unanalyzable_message(package: &str, alias: &str, reason: &str) -> String {
    format!(
        "cannot verify {}: imports alias \"{alias}\" in package {package} cannot be resolved ({reason}); write a static imports target that resolves to a local script or package so this check can verify nested imports",
        super::RULE_ID
    )
}
