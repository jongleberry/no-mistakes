use crate::config::rules::RuleOptions;
use anyhow::{Context, Result};
use jsonc_parser::ParseOptions;
use serde::Deserialize;
use serde_yaml::Value;
use std::path::Path;

#[derive(Deserialize)]
struct Document {
    #[serde(default)]
    rules: Vec<RuleRow>,
}

#[derive(Deserialize)]
struct RuleRow {
    #[serde(flatten)]
    id: crate::config::rules::RawRuleId,
    #[serde(default = "enabled")]
    enabled: bool,
    #[serde(default)]
    options: RuleOptions,
}

fn enabled() -> bool {
    true
}

/// Enabled applications of `rule_id`, in document order.
///
/// A document that parses and has no matching rule returns an empty list.
/// A document that cannot be parsed is an error: the caller must not treat
/// that as an empty allow list. `path` selects the same formats as config
/// load: YAML, JSON, and JSONC (comments and trailing commas).
pub fn enabled_rule_options(
    document: &str,
    path: &Path,
    rule_id: &str,
) -> Result<Vec<RuleOptions>> {
    let parsed = parse_document(document, path).with_context(|| {
        format!(
            "parse config while comparing allow lists for {rule_id} ({})",
            path.display()
        )
    })?;
    Ok(parsed
        .rules
        .into_iter()
        .filter(|rule| rule.enabled && rule.id.rule == rule_id)
        .map(|rule| rule.options)
        .collect())
}

fn parse_document(document: &str, path: &Path) -> Result<Document> {
    Ok(serde_yaml::from_value(parse_value(document, path)?)?)
}

/// Parse YAML, JSON or JSONC (by extension) into one value.
pub(super) fn parse_value(document: &str, path: &Path) -> Result<Value> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    Ok(match extension {
        Some("json") => serde_yaml::to_value(serde_json::from_str::<serde_json::Value>(document)?)?,
        Some("jsonc") => {
            let value: serde_json::Value =
                jsonc_parser::parse_to_serde_value(document, &jsonc_options())?;
            serde_yaml::to_value(value)?
        }
        _ => serde_yaml::from_str(document)?,
    })
}

fn jsonc_options() -> ParseOptions {
    // Same strict subset as `no_mistakes::config::jsonc_parse_options`.
    ParseOptions {
        allow_comments: true,
        allow_loose_object_property_names: false,
        allow_trailing_commas: true,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_extended_string_escapes: false,
        allow_non_finite_numbers: false,
    }
}
