use super::{
    views::{Classification, Kind},
    CompiledOptions, RULE_ID,
};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{SchemaCatalog, SqlBranchJudgment, SqlStatementFileFacts};
use crate::codebase::rules::{
    native_sql_advice::NativeSqlAdvice, PostgresFindings, VariantFindingDedup,
};
use no_mistakes_postgres_sql::statement_facts::{SqlFactSite, SqlViewUseFact};
use no_mistakes_rule_kernel::finding::RuleFinding;

const UNKNOWN: &str = "Cannot classify the view as plain or materialized";
pub(super) const CHECK: &str = "whole-row-view-use";

pub(super) struct ViewReport<'a> {
    classifier: &'a Classification,
    opts: &'a CompiledOptions,
    facts: &'a dyn SqlFactContext,
    catalog: Option<&'a SchemaCatalog>,
}

impl<'a> ViewReport<'a> {
    pub(super) fn new(
        opts: &'a CompiledOptions,
        facts: &'a dyn SqlFactContext,
    ) -> anyhow::Result<Option<Self>> {
        let Some(classifier) = opts.view_classification.as_ref() else {
            return Ok(None);
        };
        let catalog = (!classifier.catalog_path.is_empty())
            .then(|| {
                facts
                    .prepared()
                    .postgres_schema_catalog(&classifier.catalog_path)
            })
            .transpose()?;
        Ok(Some(Self {
            classifier,
            catalog,
            opts,
            facts,
        }))
    }

    pub(super) fn judge(&self, statement: &SqlStatementFileFacts) -> SqlBranchJudgment {
        let mut unresolved = false;
        for usage in &statement.view_uses {
            match self.kind(usage) {
                Kind::Plain if self.invalid_use(usage) => {
                    return SqlBranchJudgment::violation(true)
                }
                Kind::Unknown => unresolved = true,
                _ => {}
            }
        }
        if unresolved {
            SqlBranchJudgment::abstain(UNKNOWN)
        } else {
            SqlBranchJudgment::clear()
        }
    }

    pub(super) fn report(
        &self,
        file: &str,
        source: Option<&str>,
        statement: &SqlStatementFileFacts,
        dedup: &mut VariantFindingDedup<'_>,
        findings: &mut PostgresFindings,
        advice: Option<&NativeSqlAdvice>,
    ) {
        for (index, usage) in statement.view_uses.iter().enumerate() {
            let kind = self.kind(usage);
            let line = usage.line.max(1);
            let mut target = usage.relation.clone();
            let message = match kind {
                Kind::Plain if self.invalid_use(usage) => format!(
                    "{file}:{line}: plain view `{target}` must be embedded as a whole row with to_jsonb, row_to_json, or to_json through an equality on its ID. For other reads, join the base table directly with the required predicates."
                ),
                Kind::Unknown if self.opts.fail_unanalyzable => {
                    let message = format!(
                        "{file}:{line}: cannot classify `{target}` as plain or materialized; add it to the schema catalog or the explicit views lists"
                    );
                    target = "unanalyzable".to_owned();
                    message
                }
                Kind::Unknown if self.opts.advise_unanalyzable => {
                    if let Some(advice) = advice {
                        advice.record_subcheck(self.facts, RULE_ID, &self.opts.embedded, file, line, (CHECK, &format!("{UNKNOWN}: {target}")));
                    }
                    continue;
                }
                _ => continue,
            };
            dedup.push(
                findings,
                statement,
                SqlFactSite::ViewUse(index),
                source,
                RuleFinding {
                    causes: Vec::new(),
                    rule: RULE_ID.to_owned(),
                    file: file.to_owned(),
                    line,
                    message,
                    import: None,
                    target: Some(target),
                },
            );
        }
    }

    fn invalid_use(&self, usage: &SqlViewUseFact) -> bool {
        if !usage.whole_row_on_id {
            return true;
        }
        if !usage.column_aliases.is_empty() {
            return self
                .catalog
                .and_then(|catalog| catalog.view_column_layout(&usage.relation))
                .is_none_or(|layout| {
                    let mut columns = layout.iter().enumerate().map(|(index, name)| {
                        (name, usage.column_aliases.get(index).unwrap_or(name))
                    });
                    !columns
                        .clone()
                        .any(|(name, alias)| name == "id" && alias == "id")
                        || columns.any(|(_, alias)| usage.unqualified_columns.contains(alias))
                });
        }
        !usage.unqualified_columns.is_empty()
            && self
                .catalog
                .and_then(|catalog| catalog.view_column_names(&usage.relation))
                .is_some_and(|columns| {
                    usage
                        .unqualified_columns
                        .iter()
                        .any(|column| columns.contains(column))
                })
    }

    fn kind(&self, usage: &SqlViewUseFact) -> Kind {
        self.classifier.kind(&usage.relation, self.catalog)
    }
}
