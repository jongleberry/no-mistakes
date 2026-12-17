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
mod manifest;

pub use manifest::ManifestExport;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    #[serde(rename = "embeddedScenarios")]
    embedded_scenarios: Option<Vec<embedded::Scenario>>,
    #[serde(default)]
    directory: Option<String>,
    shapes: BTreeSet<SqlQueryComplexity>,
    #[serde(default, rename = "scenarioManifests")]
    scenario_manifests: Option<Vec<manifest::Export>>,
}

pub struct Compiled {
    scenarios:
        HashMap<no_mistakes_postgres_sql::statement_facts::PlanStatementKey, embedded::Scenario>,
    /// Plan-file directory. `"."` when SQL-file plan checks are off.
    directory: PathBuf,
    check_sql_files: bool,
    shapes: BTreeSet<SqlQueryComplexity>,
    manifests: Vec<ManifestExport>,
}

pub fn compile(options: &Options) -> Result<Compiled> {
    ensure!(
        !options.shapes.is_empty(),
        "{RULE_ID} option planEvidence.shapes: must select at least one query shape"
    );
    let scenarios = embedded::compile(options.embedded_scenarios.as_deref())?;
    let manifests = manifest::compile_entries(options.scenario_manifests.as_deref())?;
    let (directory, check_sql_files) =
        compiled_directory(options, !scenarios.is_empty(), !manifests.is_empty())?;
    Ok(Compiled {
        scenarios,
        directory,
        check_sql_files,
        shapes: options.shapes.clone(),
        manifests,
    })
}

fn compiled_directory(
    options: &Options,
    scenarios: bool,
    manifests: bool,
) -> Result<(PathBuf, bool)> {
    match &options.directory {
        Some(directory) => Ok((relative_directory(directory)?, true)),
        None if scenarios => Err(anyhow!(
            "{RULE_ID} option planEvidence.directory is required when embeddedScenarios is set"
        )),
        None if manifests => Ok((PathBuf::from("."), false)),
        None => Err(anyhow!(
            "{RULE_ID} option planEvidence.directory is required unless scenarioManifests is set"
        )),
    }
}

fn relative_directory(directory: &str) -> Result<PathBuf> {
    ensure!(
        !is_portably_absolute_path(Path::new(directory)) && !directory.contains('\\'),
        "{RULE_ID} option planEvidence.directory: expected a repository-relative directory"
    );
    if matches!(directory, "." | "./") {
        return Ok(PathBuf::from("."));
    }
    normalize_catalog_path(directory).map_err(|_| {
        anyhow!("{RULE_ID} option planEvidence.directory: expected a repository-relative directory")
    })
}

pub fn collect(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    options: &Compiled,
    artifact_json_valid: impl Fn(&Path) -> bool,
) -> Result<(Vec<RuleFinding>, Option<PathBuf>)> {
    if !options.check_sql_files {
        return Ok((Vec::new(), None));
    }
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

    pub fn has_manifests(&self) -> bool {
        !self.manifests.is_empty()
    }

    pub fn manifests(&self) -> &[ManifestExport] {
        &self.manifests
    }
}
