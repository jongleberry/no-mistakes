use anyhow::{bail, ensure, Context, Result};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod flat;
mod load;
pub(super) use load::load;

type Object = Map<String, Value>;

#[derive(Default)]
pub(super) struct StaticConfig {
    levels: Vec<Layer>,
    flat: bool,
}

struct Layer {
    files: Option<Vec<globset::GlobMatcher>>,
    rules: BTreeMap<String, bool>,
}

pub(super) fn canonical_rule(id: &str) -> &str {
    id.strip_prefix("eslint/").unwrap_or(id)
}

impl StaticConfig {
    pub(super) fn enforces(&self, file: &str, rule: &str) -> bool {
        if file
            .split('/')
            .any(|part| matches!(part, "node_modules" | ".git"))
        {
            return false;
        }
        let rule = if self.flat {
            rule
        } else {
            canonical_rule(rule)
        };
        if !matches!(
            rule,
            "no-var"
                | "no-redeclare"
                | "prefer-const"
                | "no-extend-native"
                | "no-proto"
                | "no-eval"
                | "no-new-func"
                | "no-with"
                | "prefer-object-spread"
        ) {
            return false;
        }
        let applicable = |layer: &&Layer| {
            layer
                .files
                .as_ref()
                .is_none_or(|patterns| patterns.iter().any(|pattern| pattern.is_match(file)))
        };
        if self.flat
            && !file.ends_with(".js")
            && !file.ends_with(".mjs")
            && !file.ends_with(".cjs")
            && !self
                .levels
                .iter()
                .filter(applicable)
                .any(|layer| layer.files.is_some())
        {
            return false;
        }
        self.levels
            .iter()
            .rev()
            .filter(applicable)
            .find_map(|layer| layer.rules.get(rule))
            .copied()
            .unwrap_or(false)
    }
}

fn allowed_keys(object: &Object, keys: &[&str]) -> Result<()> {
    ensure!(
        object.keys().all(|key| keys.contains(&key.as_str())),
        "unsupported lint config setting"
    );
    Ok(())
}

fn layer(object: &Object, flat: bool) -> Result<Layer> {
    let files = object
        .get("files")
        .map(|value| -> Result<_> {
            let patterns = value.as_array().context("expected files array")?;
            ensure!(!patterns.is_empty(), "empty files array");
            patterns
                .iter()
                .map(|value| {
                    let pattern = value.as_str().context("expected literal file pattern")?;
                    ensure!(
                        pattern.contains('/')
                            && !pattern.starts_with('/')
                            && !pattern.contains("..")
                            && pattern
                                .bytes()
                                .all(|ch| ch.is_ascii_alphanumeric() || b"_./-*".contains(&ch)),
                        "unsupported lint file glob"
                    );
                    ensure!(
                        !pattern.ends_with("/**") || !flat,
                        "ESLint requires an extension or basename in files globs"
                    );
                    Ok(globset::GlobBuilder::new(pattern)
                        .literal_separator(true)
                        .build()?
                        .compile_matcher())
                })
                .collect()
        })
        .transpose()?;
    let mut rules = BTreeMap::new();
    if let Some(value) = object.get("rules") {
        for (id, value) in value.as_object().context("expected rule map")? {
            let severity = if let Some(values) = value.as_array() {
                values.first().context("empty rule configuration")?
            } else {
                value
            };
            let error = match (severity.as_str(), severity.as_f64()) {
                (Some("error"), _) | (None, Some(2.0)) => true,
                (Some("deny"), _) if !flat => true,
                (Some("allow"), _) if !flat => false,
                (Some("off" | "warn"), _) | (None, Some(0.0 | 1.0)) => false,
                _ => bail!("unsupported lint severity"),
            };
            ensure!(
                value.as_array().is_none_or(|values| values.len() == 1),
                "only default lint rule options are supported"
            );
            let id = if flat {
                id.as_str()
            } else {
                canonical_rule(id)
            };
            ensure!(
                rules.insert(id.into(), error).is_none(),
                "ambiguous lint rule aliases"
            );
        }
    }
    Ok(Layer { files, rules })
}
