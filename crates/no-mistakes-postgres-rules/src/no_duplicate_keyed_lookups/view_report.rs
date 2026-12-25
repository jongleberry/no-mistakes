use super::{
    views::{Classification, Kind},
    CompiledOptions, RULE_ID,
};
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlBranchJudgment, SqlResidualReason, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statement_facts::{SqlFactSite, SqlViewUseFact};
use no_mistakes_rule_kernel::finding::RuleFinding;

mod ownership;
use ownership::{Uncertainty, Verdict};
pub const CHECK: &str = "whole-row-view-use";

pub enum ViewEvent {
    Finding(SqlFactSite, RuleFinding),
    Advice(SqlFactSite, usize, String),
}

pub struct ViewReport<'a> {
    classifier: &'a Classification,
    opts: &'a CompiledOptions,
    catalog: Option<&'a SchemaCatalog>,
}

impl<'a> ViewReport<'a> {
    pub fn new(
        opts: &'a CompiledOptions,
        load: impl FnOnce(&str) -> anyhow::Result<&'a SchemaCatalog>,
    ) -> anyhow::Result<Option<Self>> {
        let Some(classifier) = opts.view_classification.as_ref() else {
            return Ok(None);
        };
        let catalog = (!classifier.catalog_path.is_empty())
            .then(|| load(&classifier.catalog_path))
            .transpose()?;
        if let Some(catalog) = catalog {
            classifier.validate_catalog_fallback(catalog)?;
        }
        Ok(Some(Self {
            classifier,
            catalog,
            opts,
        }))
    }

    pub fn judge(&self, statement: &SqlStatementFileFacts) -> SqlBranchJudgment {
        let mut unresolved = None;
        for usage in &statement.view_uses {
            match self.verdict(usage) {
                Verdict::Invalid => return SqlBranchJudgment::violation(true),
                Verdict::Uncertain(reason) => {
                    unresolved.get_or_insert(reason);
                }
                Verdict::Clear => {}
            }
        }
        unresolved.map_or_else(SqlBranchJudgment::clear, |reason| {
            SqlBranchJudgment::abstain(match reason {
                Uncertainty::Kind => SqlResidualReason::UnclassifiedView,
                Uncertainty::Columns => SqlResidualReason::UnverifiedViewColumns,
            })
        })
    }

    pub fn report(
        &self,
        file: &str,
        statement: &SqlStatementFileFacts,
        mut emit: impl FnMut(ViewEvent),
    ) {
        for (index, usage) in statement.view_uses.iter().enumerate() {
            let line = usage.line.max(1);
            let mut target = usage
                .database_qualified_relation
                .as_ref()
                .unwrap_or(&usage.relation)
                .clone();
            let message = match self.verdict(usage) {
                Verdict::Invalid => format!(
                    "{file}:{line}: plain view `{target}` must be embedded as a whole row with to_jsonb, row_to_json, or to_json through an equality on its ID. For other reads, join the base table directly with the required predicates."
                ),
                Verdict::Uncertain(reason) if self.opts.fail_unanalyzable => {
                    let message = format!("{file}:{line}: {}", reason.error(&target));
                    target = "unanalyzable".to_owned();
                    message
                }
                Verdict::Uncertain(reason) if self.opts.advise_unanalyzable => {
                    emit(ViewEvent::Advice(SqlFactSite::ViewUse(index),line,format!("{}: {target}", reason.description())));
                    continue;
                }
                _=>continue,
            };
            emit(ViewEvent::Finding(
                SqlFactSite::ViewUse(index),
                RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_owned(),
                    file: file.to_owned(),
                    line,
                    message,
                    import: None,
                    target: Some(target),
                },
            ));
        }
    }

    fn verdict(&self, usage: &SqlViewUseFact) -> Verdict {
        match self.classifier.kind(
            &usage.relation,
            usage.database_qualified_relation.as_deref(),
            self.catalog,
        ) {
            Kind::Plain => ownership::plain_view(usage, self.catalog),
            Kind::Unknown => Verdict::Uncertain(Uncertainty::Kind),
            _ => Verdict::Clear,
        }
    }
}
