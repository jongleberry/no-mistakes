use super::{Compiled, RuleFinding, RULE_ID};
use anyhow::{anyhow, ensure, Result};
use no_mistakes_postgres_engine::catalog::normalize_catalog_path;
use no_mistakes_postgres_sql::statement_facts::SqlPlanQuery;
use no_mistakes_rule_kernel::paths::is_portably_absolute_path;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Export {
    file: String,
    binding: String,
}

pub struct ManifestExport {
    file: String,
    binding: String,
}

impl ManifestExport {
    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn binding(&self) -> &str {
        &self.binding
    }
}

pub(super) fn compile_entries(entries: Option<&[Export]>) -> Result<Vec<ManifestExport>> {
    let Some(entries) = entries else {
        return Ok(Vec::new());
    };
    let option = format!("{RULE_ID} option planEvidence.scenarioManifests");
    ensure!(
        !entries.is_empty(),
        "{option}: expected at least one manifest export"
    );
    let mut seen = BTreeSet::new();
    let mut manifests = Vec::new();
    for entry in entries {
        ensure!(
            js_binding(&entry.binding),
            "{option}: invalid binding `{}` in {}",
            entry.binding,
            entry.file
        );
        ensure!(
            !is_portably_absolute_path(Path::new(&entry.file)) && !entry.file.contains('\\'),
            "{option}: expected a repository-relative file for binding {} in {}",
            entry.binding,
            entry.file
        );
        let relative = normalize_catalog_path(&entry.file).map_err(|_| {
            anyhow!(
                "{option}: expected a repository-relative file for binding {} in {}",
                entry.binding,
                entry.file
            )
        })?;
        let file = no_mistakes_invocation::RepoPath::slash_portable_display(&relative);
        ensure!(
            seen.insert((file.clone(), entry.binding.clone())),
            "{option}: duplicate manifest export {} in {file}",
            entry.binding
        );
        manifests.push(ManifestExport {
            file,
            binding: entry.binding.clone(),
        });
    }
    Ok(manifests)
}

impl Compiled {
    pub fn manifest_finding(
        &self,
        allowed: &BTreeSet<String>,
        file: &str,
        query: &SqlPlanQuery,
    ) -> Option<RuleFinding> {
        let names = query
            .query
            .kinds
            .intersection(&self.shapes)
            .map(|kind| kind.name())
            .collect::<Vec<_>>();
        if names.is_empty() {
            return None;
        }
        let names = names.join(", ");
        let message = if query.marker_unproven {
            format!(
                "unanalyzable plan evidence for {names}: the embedded plan-scenario marker cannot be verified"
            )
        } else if let Some(id) = query.query.plan_scenario.as_deref() {
            if allowed.contains(id) {
                return None;
            }
            format!(
                "plan scenario `{id}` for {names} is not exported by planEvidence.scenarioManifests"
            )
        } else {
            format!(
                "add a leading /* plan-scenario: <id> */ comment to this {names} query; the id must be exported by planEvidence.scenarioManifests"
            )
        };
        Some(RuleFinding {
            rule: RULE_ID.into(),
            file: file.into(),
            line: query.query.line.max(1),
            message,
            import: None,
            target: Some("plan-evidence".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
    }
}

fn js_binding(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(ch) if ch == '_' || ch == '$' || ch.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|ch| ch == '_' || ch == '$' || ch.is_ascii_alphanumeric())
}
