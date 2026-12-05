use super::{RuleFinding, RULE_ID};
use crate::codebase::postgres::{normalize_schema_catalog_path, SqlSchemaFileFacts};
use crate::codebase::rules::PostgresFindings;
use crate::codebase::ts_source::{is_portably_absolute_path, relative_slash_path, SourceStore};
use anyhow::{anyhow, ensure, Context, Result};
use no_mistakes_postgres_sql::SqlQueryComplexity;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {
    directory: String,
    shapes: BTreeSet<SqlQueryComplexity>,
}

pub(in crate::codebase::rules) struct Compiled {
    directory: PathBuf,
    shapes: BTreeSet<SqlQueryComplexity>,
}

pub(in crate::codebase::rules) fn compile(options: &Options) -> Result<Compiled> {
    ensure!(
        !is_portably_absolute_path(Path::new(&options.directory))
            && !options.directory.contains('\\'),
        "{RULE_ID} option planEvidence.directory: expected a repository-relative directory"
    );
    let directory = if matches!(options.directory.as_str(), "." | "./") {
        PathBuf::from(".")
    } else {
        normalize_schema_catalog_path(&options.directory).map_err(|_| {
            anyhow!(
                "{RULE_ID} option planEvidence.directory: expected a repository-relative directory"
            )
        })?
    };
    ensure!(
        !options.shapes.is_empty(),
        "{RULE_ID} option planEvidence.shapes: must select at least one query shape"
    );
    Ok(Compiled {
        directory,
        shapes: options.shapes.clone(),
    })
}

pub(super) fn collect(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    sources: &SourceStore,
    options: &Compiled,
    findings: &mut PostgresFindings,
) -> Result<()> {
    let repository = root
        .canonicalize()
        .context("resolve repository for PostgreSQL plan evidence")?;
    let directory = repository
        .join(&options.directory)
        .canonicalize()
        .ok()
        .filter(|path| path.starts_with(&repository) && path.is_dir());
    let mut known = HashMap::new();
    for file in files {
        for query in &file.complex_queries {
            let names: Vec<_> = query
                .kinds
                .intersection(&options.shapes)
                .map(|kind| kind.name())
                .collect();
            if names.is_empty() {
                continue;
            }
            let names = names.join(", ");
            let id = query.plan_scenario.as_deref();
            let message = match id {
                Some(id)
                    if *known
                        .entry(id.to_string())
                        .or_insert_with(|| artifact_exists(directory.as_deref(), sources, id)) =>
                {
                    continue;
                }
                Some(id) => format!(
                    "plan scenario `{id}` for {names} has no JSON artifact in {}",
                    options.directory.display()
                ),
                None if file.query_marker_tokens_unavailable => format!(
                    "unanalyzable plan evidence for {names}: SQL tokenization failed, so the plan-scenario marker cannot be verified"
                ),
                None => format!(
                    "add a `-- plan-scenario: <id>` comment above this {names} query and check in its JSON plan artifact"
                ),
            };
            findings.push(RuleFinding {
                rule: RULE_ID.into(),
                file: relative_slash_path(root, &file.path),
                line: query.line,
                message,
                import: None,
                target: Some("plan-evidence".into()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            });
        }
    }
    Ok(())
}

fn artifact_exists(directory: Option<&Path>, sources: &SourceStore, id: &str) -> bool {
    directory.is_some_and(|directory| {
        directory
            .join(format!("{id}.json"))
            .canonicalize()
            .ok()
            .filter(|path| path.starts_with(directory) && path.is_file())
            .is_some_and(|path| sources.parse_json_path(&path).is_ok())
    })
}
