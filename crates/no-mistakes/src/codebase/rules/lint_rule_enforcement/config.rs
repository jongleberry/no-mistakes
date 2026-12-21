use anyhow::{bail, ensure, Context, Result};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod additional;
mod flat;
pub(super) use additional::supported_rules;
mod load;
pub(super) use load::load;

type Object = Map<String, Value>;

#[derive(Default)]
pub(super) struct StaticConfig {
    levels: Vec<Layer>,
    kind: Option<super::Linter>,
}

struct Layer {
    files: Option<Vec<FilePattern>>,
    directory: String,
    rules: BTreeMap<String, bool>,
}

struct FilePattern {
    matcher: globset::GlobMatcher,
    selects_extensions: bool,
}

impl Layer {
    fn matches(&self, file: &str, select_extension: bool) -> bool {
        self.files.as_ref().map_or(!select_extension, |patterns| {
            file.strip_prefix(&self.directory).is_some_and(|relative| {
                patterns.iter().any(|pattern| {
                    (!select_extension || pattern.selects_extensions)
                        && pattern.matcher.is_match(relative)
                })
            })
        })
    }
}

pub(super) const SUPPORTED_RULES: &[&str] = &[
    "no-var",
    "no-redeclare",
    "prefer-const",
    "no-extend-native",
    "no-proto",
    "no-eval",
    "no-new-func",
    "no-with",
    "prefer-object-spread",
];

pub(super) fn canonical_rule(id: &str) -> &str {
    match id {
        "typescript/no-redeclare"
        | "@typescript-eslint/no-redeclare"
        | "typescript-eslint/no-redeclare"
        | "typescript_eslint/no-redeclare" => "no-redeclare",
        _ => id.strip_prefix("eslint/").unwrap_or(id),
    }
}

impl StaticConfig {
    pub(super) fn rule_identity<'a>(&self, rule: &'a str) -> &'a str {
        if self.kind.is_some() {
            rule
        } else {
            canonical_rule(rule)
        }
    }

    pub(super) fn uses_eslint_directives(&self) -> bool {
        matches!(
            self.kind,
            Some(super::Linter::Legacy | super::Linter::Eslint)
        )
    }

    pub(super) fn enforces(&self, file: &str, rule: &str) -> bool {
        if file
            .split('/')
            .any(|part| matches!(part, "node_modules" | ".git"))
        {
            return false;
        }
        let rule = self.rule_identity(rule);
        if !supported_rules(self.kind.unwrap_or(super::Linter::Oxlint)).contains(&rule) {
            return false;
        }
        if matches!(self.kind, Some(super::Linter::Eslint))
            && !file.ends_with(".js")
            && !file.ends_with(".mjs")
            && !file.ends_with(".cjs")
            && !self.levels.iter().any(|layer| layer.matches(file, true))
        {
            return false;
        }
        if self
            .levels
            .iter()
            .any(|layer| !file.starts_with(&layer.directory) && layer.rules.contains_key(rule))
        {
            return false;
        }
        self.levels
            .iter()
            .rev()
            .filter(|layer| layer.matches(file, false))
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
                            && !pattern.contains("//")
                            && pattern
                                .bytes()
                                .all(|ch| ch.is_ascii_alphanumeric() || b"_./-*".contains(&ch)),
                        "unsupported lint file glob"
                    );
                    ensure!(
                        !flat || !pattern.starts_with("./"),
                        "unsupported ESLint file prefix"
                    );
                    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
                    Ok(FilePattern {
                        matcher: globset::GlobBuilder::new(pattern)
                            .literal_separator(true)
                            .build()?
                            .compile_matcher(),
                        selects_extensions: !pattern.ends_with("/*") && !pattern.ends_with("/**"),
                    })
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
            let key = if flat { id } else { canonical_rule(id) };
            ensure!(
                flat || key != id
                    || id
                        .rsplit_once('/')
                        .is_none_or(|(_, name)| { !SUPPORTED_RULES.contains(&name) }),
                "unsupported qualified Oxlint rule ID"
            );
            ensure!(
                rules.insert(key.into(), error).is_none(),
                "ambiguous lint rule aliases"
            );
        }
    }
    Ok(Layer {
        files,
        rules,
        directory: String::new(),
    })
}
