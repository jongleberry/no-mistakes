use super::super::Linter;
use super::{allowed_keys, layer, Layer, Object, StaticConfig};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::path::Path;

pub(in crate::lint_rule_enforcement) fn supported_rules(kind: Linter) -> &'static [&'static str] {
    match kind {
        Linter::Biome => &[
            "suspicious/noVar",
            "style/useConst",
            "suspicious/noRedeclare",
        ],
        _ => super::SUPPORTED_RULES,
    }
}

impl StaticConfig {
    pub(in crate::lint_rule_enforcement) fn biome(&self) -> bool {
        matches!(self.kind, Some(Linter::Biome))
    }
}

pub(super) fn parse(root: &Path, path: &Path, text: &str, kind: Linter) -> Result<StaticConfig> {
    let biome = matches!(kind, Linter::Biome);
    let extension = path.extension().and_then(|s| s.to_str());
    let value: Value = match extension {
        Some("json" | "jsonc") => {
            jsonc_parser::parse_to_serde_value::<Option<Value>>(text, &Default::default())?
                .context("empty configuration")?
        }
        Some("yaml" | "yml") | None if !biome => serde_yaml::from_str(text)?,
        _ => anyhow::bail!("unsupported configuration format"),
    };
    let object = value.as_object().context("expected config object")?;
    let mut levels = vec![section(object, biome, false)?];
    if let Some(overrides) = object.get("overrides") {
        for entry in overrides.as_array().context("expected overrides array")? {
            levels.push(section(
                entry.as_object().context("expected override")?,
                biome,
                true,
            )?);
        }
    }
    let parent = path.parent().context("missing directory")?;
    if parent != root {
        let directory = no_mistakes_core::codebase::ts_source::relative_slash_path(root, parent);
        for level in &mut levels {
            level.directory = format!("{directory}/");
        }
    }
    Ok(StaticConfig {
        levels,
        kind: Some(kind),
    })
}

fn section(object: &Object, biome: bool, scoped: bool) -> Result<Layer> {
    let keys: &[&str] = match (biome, scoped) {
        (true, false) => &["$schema", "linter", "overrides"],
        (true, true) => &["includes", "linter"],
        (false, false) => &["root", "rules", "overrides", "env", "globals", "plugins"],
        (false, true) => &["files", "rules"],
    };
    allowed_keys(object, keys)?;
    let mut normalized = Object::new();
    if scoped {
        let files = object
            .get(if biome { "includes" } else { "files" })
            .context("missing patterns")?;
        let patterns = if !biome && files.is_string() {
            json!([files])
        } else {
            files.clone()
        };
        normalized.insert("files".into(), patterns);
    }
    if biome {
        if let Some(linter) = object.get("linter") {
            normalized.insert("rules".into(), biome_rules(linter)?);
        }
    } else if let Some(rules) = object.get("rules") {
        normalized.insert("rules".into(), rules.clone());
    }
    if let Some(globals) = object.get("globals") {
        normalized.insert("globals".into(), globals.clone());
    }
    layer(&normalized, true)
}

fn biome_rules(linter: &Value) -> Result<Value> {
    let linter = linter.as_object().context("expected linter object")?;
    allowed_keys(linter, &["enabled", "rules"])?;
    ensure!(
        linter.get("enabled").is_none_or(|v| v == true),
        "disabled linter"
    );
    let mut result = Object::new();
    if let Some(rules) = linter.get("rules") {
        for (group, entries) in rules.as_object().context("expected rule groups")? {
            if group == "recommended" && entries.is_boolean() {
                continue;
            }
            for (name, level) in entries.as_object().context("expected rule group")? {
                if name == "recommended" && level.is_boolean() {
                    continue;
                }
                let level = if let Some(rule) = level.as_object() {
                    allowed_keys(rule, &["level", "options"])?;
                    rule.get("level").context("expected Biome rule level")?
                } else {
                    level
                };
                ensure!(
                    matches!(level.as_str(), Some("error" | "warn" | "off" | "info")),
                    "unsupported Biome rule"
                );
                result.insert(
                    format!("{group}/{name}"),
                    json!(if level == "error" { "error" } else { "off" }),
                );
            }
        }
    }
    Ok(Value::Object(result))
}
