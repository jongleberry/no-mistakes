mod creators;
mod reasons;
use super::super::{sql_rel, CompiledOptions, RULE_ID};
use super::{indexes::usable, SchemaCatalog};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{
    CatalogIndexInfo, EmbeddedSqlOptions, SqlObligationVerdict, SqlVerdictStatus,
};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_postgres_sql::{bound_expr, parse_postgres_expression, parse_postgres_sql};
use sqlparser::ast::Statement;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const CHECK: &str = "narrower-partial-twin";
struct Partial<'a> {
    index: &'a CatalogIndexInfo,
    key: (Vec<String>, BTreeSet<String>),
    conjuncts: BTreeSet<String>,
}

fn project<'a>(index: &'a CatalogIndexInfo, predicate: &str) -> Option<Partial<'a>> {
    let predicate = parse_postgres_expression(predicate)?;
    let mut statements = parse_postgres_sql(&index.definition).ok()?.into_iter();
    let Statement::CreateIndex(definition) = statements.next()? else {
        return None;
    };
    if statements.next().is_some() || definition.columns.is_empty() {
        return None;
    }
    let mut conjuncts = Vec::new();
    bound_expr::conjuncts_of(&predicate, &mut conjuncts);
    Some(Partial {
        index,
        key: (
            definition.columns.iter().map(ToString::to_string).collect(),
            definition.include.iter().map(ToString::to_string).collect(),
        ),
        conjuncts: conjuncts.iter().map(ToString::to_string).collect(),
    })
}

pub(in crate::codebase::rules::postgres_redundant_index) struct Context<'a> {
    pub root: &'a Path,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub facts: &'a CheckFactMap,
    pub options: &'a CompiledOptions,
}

impl Context<'_> {
    pub(in crate::codebase::rules::postgres_redundant_index) fn advise(
        self,
        catalog_path: &str,
        catalog: &SchemaCatalog,
    ) -> anyhow::Result<()> {
        let creators = creators::collect(&self, catalog)?;
        let mut tokens = BTreeMap::new();
        let tables = catalog.tables().map(|table| {
            (
                &table.name,
                catalog.table_line(&table.name),
                table.indexes.as_slice(),
            )
        });
        let views = catalog
            .views()
            .filter(|view| view.materialized)
            .filter_map(|view| {
                Some((
                    &view.name,
                    catalog.view_line(&view.name),
                    view.indexes.as_deref()?,
                ))
            });
        for (relation, catalog_line, catalog_indexes) in tables.chain(views) {
            let mut indexes = Vec::new();
            for index in catalog_indexes {
                let Some(predicate) = index
                    .predicate
                    .as_deref()
                    .filter(|_| index.access_method == "btree" && usable(index))
                else {
                    continue;
                };
                if let Some(partial) = project(index, predicate) {
                    indexes.push(partial);
                } else {
                    let source = self
                        .sources
                        .read_source_path(&self.root.join(catalog_path))?;
                    self.report(
                        catalog_path.into(),
                        catalog_line,
                        &source,
                        SqlVerdictStatus::Abstain,
                        format!(
                            "Cannot analyze partial index {}.{} for narrower twins: its catalog predicate or definition could not be parsed.",
                            relation, index.name,
                        ),
                    );
                }
            }
            for narrow in &indexes {
                if narrow.index.unique || narrow.index.primary || narrow.index.constraint_backed {
                    continue;
                }
                let Some(broad) = indexes
                    .iter()
                    .filter(|broad| {
                        narrow.key == broad.key
                            && narrow.conjuncts.len() > broad.conjuncts.len()
                            && narrow.conjuncts.is_superset(&broad.conjuncts)
                    })
                    .max_by_key(|broad| (broad.conjuncts.len(), &broad.index.name))
                else {
                    continue;
                };
                let key = (relation.clone(), narrow.index.name.clone());
                let name = format!("{}.{}", key.0, key.1);
                if self
                    .options
                    .narrower_partial_twin_reasons
                    .contains_key(&name)
                {
                    continue;
                }
                let creator_key = (
                    key.0,
                    no_mistakes_postgres_sql::idents::catalog_name_key(&key.1),
                );
                let creator = creators
                    .get(&creator_key)
                    .and_then(|sites| match sites.as_slice() {
                        [creator] => Some(*creator),
                        _ => None,
                    });
                let (file, line, source) = if let Some(creator) = creator {
                    let Some(source) = creators::read_source(&self, creator.path) else {
                        continue;
                    };
                    let tokens = tokens
                        .entry(creator.path)
                        .or_insert_with(|| reasons::tokenize(&source));
                    if reasons::has_reason(tokens, creator, &self.options.allow_directive) {
                        continue;
                    }
                    (sql_rel(self.root, creator.path), creator.line, source)
                } else {
                    (
                        catalog_path.into(),
                        catalog_line,
                        self.sources
                            .read_source_path(&self.root.join(catalog_path))?,
                    )
                };
                self.report(
                    file,
                    line,
                    &source,
                    SqlVerdictStatus::Violation,
                    format!(
                        "{name} has the same keys and a strictly narrower predicate than {}. Measure whether the narrower index helps and record a reason to keep it.",
                        broad.index.name,
                    ),
                );
            }
        }
        Ok(())
    }

    fn report(
        &self,
        file: String,
        line: usize,
        source: &str,
        status: SqlVerdictStatus,
        reason: String,
    ) {
        let start = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
            .nth(line.saturating_sub(1))
            .unwrap_or(0) as u32;
        self.facts.record_sql_advisory(SqlObligationVerdict {
            profile: EmbeddedSqlOptions::default(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: CHECK.into(),
            file,
            span: (start, start),
            status,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![reason],
        });
    }
}
