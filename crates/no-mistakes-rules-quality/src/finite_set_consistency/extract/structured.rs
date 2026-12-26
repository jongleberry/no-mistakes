use super::super::yaml::{
    extract_json_sequence_value, extract_json_string_selector_value, extract_yaml_sequence_value,
    extract_yaml_string_selector_value,
};
use super::super::{FiniteSetInputs, SetSpec};
use anyhow::Result;
use no_mistakes_rule_kernel::input_failure::CheckInputFailure;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeSet;
use std::path::Path;

fn is_json_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

pub(super) fn extract(
    root: &Path,
    path: &Path,
    spec: &SetSpec,
    inputs: &dyn FiniteSetInputs,
) -> Result<BTreeSet<String>> {
    let relative = relative_slash_path(root, path);
    if is_json_path(path) {
        let value = inputs.parse_json_path(path).map_err(|error| {
            CheckInputFailure::source(
                relative.clone(),
                format!(
                    "finite set '{}': could not parse {relative} as JSON: {error}; repair the configured JSON source",
                    spec.name
                ),
            )
        })?;
        return Ok(if spec.kind == "yaml-sequence" {
            extract_json_sequence_value(&value, &spec.key)
        } else {
            extract_json_string_selector_value(&value, &spec.key)
        });
    }
    let value = inputs.parse_yaml_path(path).map_err(|error| {
        CheckInputFailure::source(
            relative.clone(),
            format!(
                "finite set '{}': could not parse {relative} as YAML: {error}; repair the configured YAML source",
                spec.name
            ),
        )
    })?;
    Ok(if spec.kind == "yaml-sequence" {
        extract_yaml_sequence_value(&value, &spec.key)
    } else {
        extract_yaml_string_selector_value(&value, &spec.key)
    })
}
