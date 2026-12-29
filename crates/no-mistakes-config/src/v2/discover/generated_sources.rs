use super::path_globs::{field_error, validate_glob};
use super::NoMistakesConfig;
use crate::source_locations::ConfigPath;
use anyhow::Result;
use std::collections::BTreeMap;

pub(super) fn validate(config: &NoMistakesConfig) -> Result<()> {
    let mut seen_names = BTreeMap::<String, usize>::new();
    for (index, entry) in config.generated_sources.iter().enumerate() {
        let base = ConfigPath::default().key("generatedSources").index(index);
        if let Some(name) = &entry.name {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                let path = base.key("name");
                return Err(field_error(
                    path.clone(),
                    format!("{path} must not be blank; remove `name` or set a non-empty label"),
                ));
            }
            if let Some(previous) = seen_names.insert(trimmed.to_string(), index) {
                let path = base.key("name");
                return Err(field_error(
                    path.clone(),
                    format!(
                        "{path} duplicates `{trimmed}` from generatedSources[{previous}]; use a distinct name or omit `name`"
                    ),
                ));
            }
        }
        if entry.inputs.is_empty() {
            let path = base.key("inputs");
            return Err(field_error(
                path.clone(),
                format!(
                    "{path} must list at least one input file or glob; add the schema, spec, or generator config paths the generator reads"
                ),
            ));
        }
        if entry.outputs.is_empty() {
            let path = base.key("outputs");
            return Err(field_error(
                path.clone(),
                format!(
                    "{path} must list at least one generated file or glob; add the paths the generator writes"
                ),
            ));
        }
        validate_patterns(&entry.inputs, &base, "inputs")?;
        validate_patterns(&entry.outputs, &base, "outputs")?;
    }
    Ok(())
}

fn validate_patterns(patterns: &[String], base: &ConfigPath, field: &str) -> Result<()> {
    for (pat_idx, pattern) in patterns.iter().enumerate() {
        let path = base.clone().key(field).index(pat_idx);
        let trimmed = pattern.trim();
        if trimmed.is_empty() {
            return Err(field_error(
                path.clone(),
                format!(
                    "{path} must not be blank; provide a repository-relative file path or glob"
                ),
            ));
        }
        if pattern.starts_with('!') {
            return Err(field_error(
                path.clone(),
                format!(
                    "{path}: leading `!` negation is not supported; list positive repository-relative paths or globs"
                ),
            ));
        }
        if is_absolute_pattern(pattern) {
            return Err(field_error(
                path.clone(),
                format!(
                    "{path}: `{pattern}` must be repository-relative; remove the leading slash or drive prefix"
                ),
            ));
        }
        if pattern.split(['/', '\\']).any(|segment| segment == "..") {
            return Err(field_error(
                path.clone(),
                format!(
                    "{path}: `{pattern}` must stay inside the repository root; replace `..` with a repository-relative path or glob"
                ),
            ));
        }
        validate_glob(pattern, &path.to_string(), || path.clone())
            .map_err(|error| field_error(path, format!("{error}; fix the glob syntax")))?;
    }
    Ok(())
}

fn is_absolute_pattern(pattern: &str) -> bool {
    if pattern.starts_with('/') || pattern.starts_with('\\') {
        return true;
    }
    let bytes = pattern.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(test)]
mod tests;
