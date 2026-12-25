use super::*;
use no_mistakes_postgres_sql::statement_facts::{PlanStatementKey, SqlPlanQuery};
use no_mistakes_postgres_sql::{SqlComplexQuery, SqlQueryComplexity};
use std::collections::BTreeSet;

pub(crate) fn compile_options(opts: &Options) -> anyhow::Result<CompiledOptions> {
    compile_with_scope(opts, || Ok(())).map(|(_, policy)| policy)
}

pub(crate) fn evidence(yaml: &str) -> plan_evidence::Compiled {
    compile_options(&serde_yaml::from_str(yaml).unwrap())
        .unwrap()
        .plan_evidence
        .unwrap()
}

pub(crate) fn compile_err(yaml: &str) -> String {
    match compile_options(&serde_yaml::from_str(yaml).unwrap()) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected a configuration error"),
    }
}

pub(crate) fn query(id: Option<&str>, unproven: bool, kind: SqlQueryComplexity) -> SqlPlanQuery {
    SqlPlanQuery {
        query: SqlComplexQuery {
            line: 4,
            kinds: BTreeSet::from([kind]),
            plan_scenario: id.map(str::to_string),
            statement_hash: String::new(),
        },
        column: 1,
        key: PlanStatementKey::scenario("SELECT DISTINCT id FROM items").unwrap(),
        marker_unproven: unproven,
    }
}

pub(crate) const MANIFEST: &str = r#"
executorNames: [query]
bannedStatements: []
planEvidence:
  shapes: [distinct]
  scenarioManifests:
    - file: ids.mts
      binding: EXPLAIN_SCENARIO_IDS
"#;
