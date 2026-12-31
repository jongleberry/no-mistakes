use super::super::{CatalogCheckInputs, Projections, Reports, RuleDef, SchemaState, Scope};
use super::{field::UNKNOWN, graph};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::{ensure, Result};
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::{
    extract_migration_facts,
    schema_state::{ColumnTypeUncertainty, PossibleTypeSchemas},
};
use std::{collections::BTreeMap, sync::Arc};

pub(in crate::codebase::postgres::catalog_checks) fn configured(
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> bool {
    rule.projects.iter().any(|n| {
        config
            .projects
            .get(n)
            .and_then(|p| p.postgres.as_ref())
            .is_some_and(|pg| !pg.django_migrations.is_empty())
    })
}

pub(in crate::codebase::postgres::catalog_checks) struct Reader {
    pub(in crate::codebase::postgres::catalog_checks) generated:
        BTreeMap<Vec<String>, Arc<Vec<SqlSchemaFileFacts>>>,
    files: graph::Files,
    failures: BTreeMap<Vec<String>, String>,
}

impl Reader {
    pub(in crate::codebase::postgres::catalog_checks) fn new(
        input: &CatalogCheckInputs<'_>,
    ) -> Result<Self> {
        Ok(Self {
            generated: BTreeMap::new(),
            files: graph::select(input)?,
            failures: BTreeMap::new(),
        })
    }

    pub(in crate::codebase::postgres::catalog_checks) fn prepare(
        &mut self,
        input: &CatalogCheckInputs<'_>,
        rule: &RuleDef,
        scope: &mut Scope,
        cache: &mut Projections,
        reports: &mut Reports,
    ) -> Result<bool> {
        if self.files.is_empty() {
            return Ok(true);
        }
        let selected: Vec<_> = self
            .files
            .iter()
            .filter(|(_, f)| rule.projects.iter().any(|n| f.projects.contains(n)))
            .map(|(n, _)| n.clone())
            .collect();
        if selected.is_empty() {
            return Ok(true);
        }
        let baseline = scope.migrations.len();
        scope.migrations.extend(selected.iter().cloned());
        let key = &scope.migrations;
        if cache.states.contains_key(key) && self.generated.contains_key(&rule.projects) {
            return Ok(true);
        }
        if !self.failures.contains_key(key) {
            match self.replay(input, rule, &key[..baseline], &selected) {
                Ok(state) => {
                    cache.states.insert(key.clone(), state);
                    return Ok(true);
                }
                Err(error) => {
                    self.failures.insert(key.clone(), format!("{error:#}"));
                }
            }
        }
        reports.warnings.insert(
            no_mistakes_postgres_engine::catalog::checks::escape_controls(&format!(
                "Skipped {}: incomplete Django schema evidence: {}",
                rule.rule, self.failures[key]
            )),
        );
        Ok(false)
    }

    fn replay(
        &mut self,
        input: &CatalogCheckInputs<'_>,
        rule: &RuleDef,
        patterns: &[String],
        selected: &[String],
    ) -> Result<SchemaState> {
        let paths = super::super::super::postgres_sql_paths(
            input.root,
            &input.facts.files,
            &super::super::super::PostgresSchemaOptions {
                sql_include: patterns.to_vec(),
            },
        )?;
        ensure!(
            paths.is_empty()
                || rule
                    .projects
                    .iter()
                    .filter_map(|n| input.config.projects.get(n)?.postgres.as_ref())
                    .all(|p| p.django_migrations.is_empty() || p.migration_order.is_some()),
            "standalone SQL and Django migrations require migrationOrder: sqlFirst"
        );
        let baseline = paths
            .iter()
            .map(|p| {
                Ok((
                    relative_slash_path(input.root, p),
                    input.facts.postgres_schema_file(p)?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        let generated = match self.generated.entry(rule.projects.clone()) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let ddl = graph::translate(input, &self.files, selected, &rule.projects)?;
                let files = ddl
                    .into_iter()
                    .map(|(name, sql)| {
                        let mut facts = extract_migration_facts(&sql.sql);
                        facts.map_migration_lines(&sql.lines);
                        facts.django_migration = true;
                        if let Some(ddl) = &mut facts.ddl_projection {
                            ddl.django_migration = true;
                        }
                        facts.set_path(self.files[&name].path.clone());
                        facts
                    })
                    .collect();
                e.insert(Arc::new(files))
            }
        };
        let names: Vec<_> = generated
            .iter()
            .map(|f| relative_slash_path(input.root, &f.path))
            .collect();
        let history: Vec<_> = baseline
            .iter()
            .map(|(n, f)| (n.as_str(), *f))
            .chain(names.iter().map(String::as_str).zip(generated.iter()))
            .collect();
        let mut state = SchemaState::from_named_files(&history);
        if let Some(gap) = state.opaque_statements.first() {
            anyhow::bail!(
                "unresolved SQL during migration replay at {}:{}: {}",
                gap.file,
                gap.line,
                gap.reason
            )
        }
        for table in state.relations.values_mut() {
            for col in &mut table.columns {
                if col.data_type == UNKNOWN && self.files.contains_key(&col.provenance.file) {
                    col.data_type.clear();
                    col.type_uncertainty = Some(ColumnTypeUncertainty {
                        origin: col.provenance.clone(),
                        possible_schemas: PossibleTypeSchemas::UnknownKey,
                    });
                }
            }
        }
        Ok(state)
    }
}

#[cfg(test)]
mod tests;
