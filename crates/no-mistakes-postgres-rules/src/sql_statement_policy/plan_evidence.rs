use super::RULE_ID;
use anyhow::{anyhow, ensure, Context, Result};
use no_mistakes_postgres_engine::{catalog::normalize_catalog_path, SqlSchemaFileFacts};
use no_mistakes_postgres_sql::SqlQueryComplexity;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::{is_portably_absolute_path, relative_slash_path};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

mod embedded;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(rename = "embeddedScenarios")]
    embedded_scenarios: Option<Vec<embedded::Scenario>>,
    directory: String,
    shapes: BTreeSet<SqlQueryComplexity>,
}

pub struct Compiled {
    scenarios:
        HashMap<no_mistakes_postgres_sql::statement_facts::PlanStatementKey, embedded::Scenario>,
    directory: PathBuf,
    shapes: BTreeSet<SqlQueryComplexity>,
}

pub fn compile(options: &Options) -> Result<Compiled> {
    ensure!(
        !is_portably_absolute_path(Path::new(&options.directory))
            && !options.directory.contains('\\'),
        "{RULE_ID} option planEvidence.directory: expected a repository-relative directory"
    );
    let directory = if matches!(options.directory.as_str(), "." | "./") {
        PathBuf::from(".")
    } else {
        normalize_catalog_path(&options.directory).map_err(|_| {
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
        scenarios: embedded::compile(options.embedded_scenarios.as_deref())?,
        directory,
        shapes: options.shapes.clone(),
    })
}

pub fn collect(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    options: &Compiled,
    artifact_json_valid: impl Fn(&Path) -> bool,
) -> Result<(Vec<RuleFinding>, Option<PathBuf>)> {
    let repository = root
        .canonicalize()
        .context("resolve repository for PostgreSQL plan evidence")?;
    let directory = repository
        .join(&options.directory)
        .canonicalize()
        .ok()
        .filter(|path| path.starts_with(&repository) && path.is_dir());
    let mut known = HashMap::new();
    let mut findings = Vec::new();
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
                    if *known.entry(id.to_string()).or_insert_with(|| {
                        artifact(directory.as_deref(), id).is_some_and(|path| artifact_json_valid(&path))
                    }) =>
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
    Ok((findings, directory))
}

fn artifact(directory: Option<&Path>, id: &str) -> Option<PathBuf> {
    let directory = directory?;
    directory
        .join(format!("{id}.json"))
        .canonicalize()
        .ok()
        .filter(|path| path.starts_with(directory) && path.is_file())
}

impl Compiled {
    pub fn has_scenarios(&self) -> bool {
        !self.scenarios.is_empty()
    }
}
