use super::comments::strip_sql_comments;
use super::locate::set_line;
pub use super::markdown::extract_markdown_table_code_cells;
use super::FiniteSetInputs;
use super::{SetSpec, TS_CALL_FIRST_STRING_ARGUMENT};
use anyhow::Result;
use no_mistakes_rule_kernel::input_failure::CheckInputFailure;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use regex::Regex;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod call;
mod literal;
mod path;
mod prefix_transform;
pub(super) mod sql_enum;
use call::extract_call_first_string_argument;
pub use path::{extract_path_regex_set, PATH_REGEX_CAPTURE};
use prefix_transform::apply_prefix_transform;

#[derive(Debug, Clone)]
pub struct ExtractedSet {
    pub file: String,
    /// 1-based line of the key or declaration the set was read from.
    pub line: usize,
    pub values: BTreeSet<String>,
    pub issues: Vec<ExtractionIssue>,
}

#[derive(Debug, Clone)]
pub struct ExtractionIssue {
    pub file: String,
    pub line: usize,
    pub message: String,
    pub target: Option<String>,
}

pub fn extract_set_with_sources(
    root: &Path,
    spec: &SetSpec,
    files: &[PathBuf],
    target_roots: &[PathBuf],
    inputs: &dyn FiniteSetInputs,
) -> Result<ExtractedSet> {
    extract_set_with_sql_cache(root, spec, files, target_roots, inputs, None)
}

pub(super) fn extract_set_with_sql_cache(
    root: &Path,
    spec: &SetSpec,
    files: &[PathBuf],
    target_roots: &[PathBuf],
    inputs: &dyn FiniteSetInputs,
    mut sql_cache: Option<&mut BTreeMap<PathBuf, sql_enum::SqlEnumFile>>,
) -> Result<ExtractedSet> {
    inputs.record_extraction();
    let mut extracted = if spec.kind == path::PATH_REGEX_CAPTURE {
        extract_path_regex_set(root, spec, files, target_roots)?
    } else {
        let paths = resolve_spec_files(root, &spec.file, target_roots);
        let mut values = BTreeSet::new();
        let mut issues = Vec::new();
        let mut line = 1;
        for (index, path) in paths.iter().enumerate() {
            if let Some(key) = spec.literal_key() {
                let declaration =
                    literal::extract(root, path, key, inputs, &mut values, &mut issues);
                if index == 0 {
                    line = declaration;
                }
                continue;
            }
            if spec.kind == TS_CALL_FIRST_STRING_ARGUMENT {
                extract_call_first_string_argument(
                    root,
                    path,
                    spec,
                    inputs,
                    &mut values,
                    &mut issues,
                );
                continue;
            }
            if spec.kind == "sql-enum" {
                let found = if let Some(cache) = sql_cache.as_deref_mut() {
                    match cache.entry(path.clone()) {
                        Entry::Occupied(entry) => entry.get().find(&spec.target),
                        Entry::Vacant(entry) => {
                            let source = read_source(root, path, inputs)?;
                            entry.insert(sql_enum::parse(&source)).find(&spec.target)
                        }
                    }
                } else {
                    sql_enum::extract(&read_source(root, path, inputs)?, &spec.target)
                };
                if index == 0 {
                    line = found.line;
                }
                if !found.ambiguous.is_empty() {
                    issues.push(ExtractionIssue {
                        file: relative_slash_path(root, path),
                        line: found.line,
                        message: format!(
                            "`{}` is unanalyzable: it matches more than one enum ({}). Set `target` to one of them.",
                            spec.target,
                            found.ambiguous.into_iter().collect::<Vec<_>>().join(", ")
                        ),
                        target: Some(spec.target.clone()),
                    });
                }
                values.extend(found.values);
                continue;
            }
            let source = read_source(root, path, inputs)?;
            if index == 0 {
                line = set_line(spec, &source);
            }
            values.extend(match spec.kind.as_str() {
                "yaml-sequence" | "yaml-string-selector" => {
                    extract_structured_values(root, path, spec, inputs)?
                }
                "markdown-table-code-cells" => extract_markdown_table_code_cells(&source),
                _ => BTreeSet::new(),
            });
        }
        let path = paths
            .first()
            .expect("resolve_spec_files always returns at least one path");
        ExtractedSet {
            file: relative_slash_path(root, path),
            line,
            values,
            issues,
        }
    };
    apply_prefix_transform(spec, &mut extracted);
    Ok(extracted)
}

fn read_source(
    root: &Path,
    path: &Path,
    inputs: &dyn FiniteSetInputs,
) -> Result<std::sync::Arc<str>> {
    inputs.read_path(path).map_err(|error| {
        CheckInputFailure::source(relative_slash_path(root, path), error.to_string()).into()
    })
}

pub fn resolve_spec_files(root: &Path, file: &str, target_roots: &[PathBuf]) -> Vec<PathBuf> {
    let repo_path = no_mistakes_rule_kernel::paths::resolve(root, Path::new(file));
    if repo_path.exists() {
        return vec![repo_path];
    }
    let paths = target_roots
        .iter()
        .filter(|target_root| *target_root != root)
        .map(|target_root| no_mistakes_rule_kernel::paths::resolve(target_root, Path::new(file)))
        .filter(|path| path.exists())
        .collect::<Vec<_>>();
    if paths.is_empty() {
        vec![repo_path]
    } else {
        paths
    }
}

fn is_json_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}

fn extract_structured_values(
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
            super::yaml::extract_json_sequence_value(&value, &spec.key)
        } else {
            super::yaml::extract_json_string_selector_value(&value, &spec.key)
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
        super::yaml::extract_yaml_sequence_value(&value, &spec.key)
    } else {
        super::yaml::extract_yaml_string_selector_value(&value, &spec.key)
    })
}

pub use super::yaml::{
    extract_json_sequence_value, extract_json_string_selector_value, extract_yaml_sequence_value,
    extract_yaml_string_selector_value,
};

#[cfg(test)]
mod tests;
