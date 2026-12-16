use no_mistakes_rule_kernel::{finding::RuleFinding, validate_options::ConfigPath};
use serde_json::Value;
pub const RULE_ID: &str = "package-json-export-target-prefix";

#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {}

pub fn check(
    file: &str,
    manifest: &Value,
    mut line_at: impl FnMut(&ConfigPath) -> Option<usize>,
) -> Vec<RuleFinding> {
    let Some(manifest) = manifest.as_object() else {
        return vec![finding(
            file,
            1,
            "unanalyzable".into(),
            format!("{file}: cannot verify package export targets. Replace the top-level JSON value with a package manifest object."),
        )];
    };
    let Some(exports) = manifest.get("exports") else {
        return Vec::new();
    };
    let mut invalid = Vec::new();
    collect_invalid_targets(
        exports,
        ConfigPath::default().key("exports"),
        "/exports".into(),
        &mut invalid,
    );
    if invalid.is_empty() {
        return Vec::new();
    }

    invalid
        .into_iter()
        .map(|(location, pointer, defect)| {
            let line = line_at(&location)
                .unwrap_or(1);
            let message = match defect {
                TargetDefect::Prefix => format!(
                    "{file}:{line}: Node.js requires the target at {pointer} to start with \"./\". Use a path relative to the package root."
                ),
                TargetDefect::Type => format!(
                    "{file}:{line}: Node.js does not accept a boolean or number at {pointer}. Use a package-relative string or null to block the export."
                ),
            };
            finding(file, line, pointer, message)
        })
        .collect()
}

enum TargetDefect {
    Prefix,
    Type,
}

fn collect_invalid_targets(
    target: &Value,
    location: ConfigPath,
    pointer: String,
    invalid: &mut Vec<(ConfigPath, String, TargetDefect)>,
) {
    match target {
        Value::String(value) if !value.starts_with("./") => {
            invalid.push((location, pointer, TargetDefect::Prefix));
        }
        Value::Bool(_) | Value::Number(_) => {
            invalid.push((location, pointer, TargetDefect::Type));
        }
        Value::Object(entries) => {
            for (key, value) in entries {
                let escaped = key.replace('~', "~0").replace('/', "~1");
                collect_invalid_targets(
                    value,
                    location.clone().key(key),
                    format!("{pointer}/{escaped}"),
                    invalid,
                );
            }
        }
        Value::String(_) | Value::Null | Value::Array(_) => {}
    }
}

pub fn finding(file: &str, line: usize, target: String, message: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message,
        import: None,
        target: Some(target),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
