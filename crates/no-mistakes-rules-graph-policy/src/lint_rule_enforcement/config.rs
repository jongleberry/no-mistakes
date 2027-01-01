use anyhow::{ensure, Context, Result};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod additional;
mod files;
mod flat;
mod globals;
pub(super) use additional::supported_rules;
use files::Scope;
mod level;
use level::Level;
pub(super) use level::Shortfall;
mod load;
pub(super) use load::load;

type Object = Map<String, Value>;

#[derive(Default)]
pub(super) struct StaticConfig {
    levels: Vec<Layer>,
    kind: Option<super::Linter>,
}

struct Layer {
    files: Scope,
    directory: String,
    globals: Object,
    rules: BTreeMap<String, Level>,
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

    pub(super) fn level(&self, file: &str, rule: &str) -> Level {
        if file
            .split('/')
            .any(|part| matches!(part, "node_modules" | ".git"))
        {
            return Level::Lower;
        }
        let rule = self.rule_identity(rule);
        if !supported_rules(self.kind.unwrap_or(super::Linter::Oxlint)).contains(&rule) {
            return Level::Lower;
        }
        if matches!(self.kind, Some(super::Linter::Eslint))
            && !file.ends_with(".js")
            && !file.ends_with(".mjs")
            && !file.ends_with(".cjs")
            && !self.levels.iter().any(|layer| layer.matches(file, true))
        {
            return Level::Lower;
        }
        let mut relevant = self
            .levels
            .iter()
            .filter(|layer| layer.rules.contains_key(rule));
        if relevant
            .clone()
            .any(|layer| !file.starts_with(&layer.directory))
        {
            return Level::Lower;
        }
        if let Some(pattern) = relevant.find_map(|layer| match &layer.files {
            Scope::Unknown(pattern) => Some(pattern),
            _ => None,
        }) {
            return Level::UnsupportedGlob(pattern.clone());
        }
        self.global_shortfall(file, rule)
            .unwrap_or_else(|| self.effective(file, rule))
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
    let files = Scope::parse(object, flat)?;
    let mut rules = BTreeMap::new();
    if let Some(value) = object.get("rules") {
        for (id, value) in value.as_object().context("expected rule map")? {
            let level = level::parse(value, flat)?;
            let key = if flat { id } else { canonical_rule(id) };
            ensure!(
                flat || key != id
                    || id
                        .rsplit_once('/')
                        .is_none_or(|(_, name)| { !SUPPORTED_RULES.contains(&name) }),
                "unsupported qualified Oxlint rule ID"
            );
            ensure!(
                rules.insert(key.into(), level).is_none(),
                "ambiguous lint rule aliases"
            );
        }
    }
    let globals = object
        .get("languageOptions")
        .and_then(Value::as_object)
        .unwrap_or(object)
        .get("globals")
        .map(|value| value.as_object().context("expected global map").cloned())
        .transpose()?
        .unwrap_or_default();
    Ok(Layer {
        globals,
        files,
        rules,
        directory: String::new(),
    })
}
