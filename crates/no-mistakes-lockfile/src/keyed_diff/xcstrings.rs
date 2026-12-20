use anyhow::{ensure, Context, Result};
use jsonc_parser::ast::{Object as JsonObject, Value as AstValue};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn entries(source: &str) -> Result<BTreeMap<String, (String, Value)>> {
    let mut root: Value = serde_json::from_str(source).context("invalid xcstrings JSON")?;
    let options = jsonc_parser::ParseOptions {
        allow_comments: false,
        allow_loose_object_property_names: false,
        allow_trailing_commas: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
    };
    if let Some(AstValue::Object(object)) =
        jsonc_parser::parse_to_ast(source, &Default::default(), &options)
            .context("invalid xcstrings JSON")?
            .value
    {
        reject_duplicate_keys(&object)?;
    }
    let Value::Object(ref mut obj) = root else {
        anyhow::bail!("expected an xcstrings JSON object");
    };
    let version = obj
        .get("version")
        .and_then(Value::as_str)
        .context("unsupported xcstrings version")?;
    ensure!(version == "1.0", "unsupported xcstrings version");
    let source_language = obj
        .get("sourceLanguage")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .context("xcstrings requires a nonempty sourceLanguage")?
        .to_string();
    let Some(Value::Object(strings)) = obj.remove("strings") else {
        anyhow::bail!("xcstrings requires a strings object");
    };
    let mut records = BTreeMap::new();
    for (key, value) in strings {
        ensure!(
            value.is_object(),
            "xcstrings entry {key:?} must be an object"
        );
        records.insert(key, (source_language.clone(), value));
    }
    Ok(records)
}

fn reject_duplicate_keys(object: &JsonObject<'_>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for prop in &object.properties {
        let name = prop.name.as_str();
        ensure!(seen.insert(name), "duplicate key {name:?}");
        reject_duplicate_keys_in_value(&prop.value)?;
    }
    Ok(())
}

fn reject_duplicate_keys_in_value(value: &AstValue<'_>) -> Result<()> {
    match value {
        AstValue::Object(object) => reject_duplicate_keys(object),
        AstValue::Array(array) => {
            for element in &array.elements {
                reject_duplicate_keys_in_value(element)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
