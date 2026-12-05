use super::{
    views::{Classification, Kind},
    CompiledOptions, RULE_ID,
};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{SchemaCatalog, SqlBranchJudgment, SqlStatementFileFacts};
use crate::codebase::rules::{
    native_sql_advice::{NativeSqlAdvice, NativeSqlAdviceCache},
    PostgresFindings, VariantFindingDedup,
};
use no_mistakes_postgres_sql::statement_facts::{SqlFactSite, SqlViewUseFact};
use no_mistakes_rule_kernel::finding::RuleFinding;

mod ownership;
use ownership::{Uncertainty, Verdict};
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
        if let Some(catalog) = catalog {
            classifier.validate_catalog_fallback(catalog)?;
        }
        Ok(Some(Self {
            classifier,
            catalog,
            opts,
            facts,
        }))
    }

    pub(super) fn judge(&self, statement: &SqlStatementFileFacts) -> SqlBranchJudgment {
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
            SqlBranchJudgment::abstain(reason.description())
        })
    }

    pub(super) fn report(
        &self,
        file: &str,
        source: Option<&str>,
        statement: &SqlStatementFileFacts,
        dedup: &mut VariantFindingDedup<'_>,
        findings: &mut PostgresFindings,
        mut advice: Option<&mut NativeSqlAdviceCache>,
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
                    if let Some(advice) = advice.as_deref_mut() {
                        let reason = format!("{}: {target}", reason.description());
                        let site = SqlFactSite::ViewUse(index);
                        let attributed = dedup.attributed_advice_source(statement, site, RULE_ID);
                        let (file, line, source) = attributed.as_ref().map_or(
                            (file, line, source.unwrap_or_default()),
                            |(file, line, source)| (file.as_str(), *line, source.as_ref()),
                        );
                        advice
                            .for_file(file, || NativeSqlAdvice::new(source))
                            .record_subcheck(
                                self.facts,
                                RULE_ID,
                                &self.opts.embedded,
                                file,
                                line,
                                (CHECK, &reason),
                            );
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
                    uncovered_lines: Vec::new(),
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
