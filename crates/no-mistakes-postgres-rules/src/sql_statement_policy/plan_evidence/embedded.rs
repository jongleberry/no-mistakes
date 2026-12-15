use super::{Compiled, RuleFinding, RULE_ID};
use anyhow::{ensure, Result};
use no_mistakes_postgres_sql::{statement_facts::PlanStatementKey, SqlComplexQuery};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Scenario {
    id: String,
    sql: String,
}

pub(super) fn compile(entries: Option<&[Scenario]>) -> Result<HashMap<PlanStatementKey, Scenario>> {
    let mut scenarios = HashMap::new();
    let Some(entries) = entries else {
        return Ok(scenarios);
    };
    let option = format!("{RULE_ID} option planEvidence.embeddedScenarios");
    ensure!(
        !entries.is_empty(),
        "{option}: expected at least one scenario"
    );
    let mut ids = HashSet::new();
    for entry in entries {
        let Scenario { id, sql } = entry;
        ensure!(
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
            "{option}: invalid scenario id `{id}`"
        );
        ensure!(ids.insert(id), "{option}: duplicate scenario id `{id}`");
        let Some(key) = PlanStatementKey::scenario(sql) else {
            anyhow::bail!("{option}: expected one SQL statement for `{id}`");
        };
        ensure!(
            scenarios.insert(key, entry.clone()).is_none(),
            "{option}: duplicate SQL for `{id}`"
        );
    }
    Ok(scenarios)
}

impl Compiled {
    pub fn finding(
        &self,
        directory: Option<&Path>,
        matches_plan: impl Fn(&Path, &str) -> Option<bool>,
        file: &str,
        query: &SqlComplexQuery,
        key: &PlanStatementKey,
    ) -> Option<RuleFinding> {
        let names = query
            .kinds
            .intersection(&self.shapes)
            .map(|kind| kind.name())
            .collect::<Vec<_>>();
        if names.is_empty() {
            return None;
        }
        let names = names.join(", ");
        let message = if let Some(Scenario { id, sql }) = self.scenarios.get(key) {
            match super::artifact(directory, id).and_then(|path| matches_plan(&path, sql)) {
                Some(true) => return None,
                Some(_) => format!(
                    "plan scenario `{id}` for {names} has stale or incomplete evidence in {}",
                    self.directory.display()
                ),
                None => format!(
                    "plan scenario `{id}` for {names} has no JSON artifact in {}",
                    self.directory.display()
                ),
            }
        } else {
            format!("add this {names} query to planEvidence.embeddedScenarios and check in its JSON plan artifact")
        };
        Some(RuleFinding {
            rule: RULE_ID.into(),
            file: file.into(),
            line: query.line.max(1),
            message,
            import: None,
            target: Some("plan-evidence".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
    }
}
