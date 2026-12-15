mod advice;
mod support;

use super::resolve::{resolve_star_target, ResolvedStarTarget};
use super::{sql_finding, CompiledOptions};
use advice::{native_advisory, physical_source, LineSpans};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlObligationVerdict, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statements::{SqlFactSite, SqlStarProjectionFact};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_language_source, RuleSources};
use std::path::Path;
use std::sync::Arc;
use support::{emit_resolved_star, record_star_uncertainty, PhysicalStarSite};

pub use advice::{evaluate_unanalyzable_calls, verdict_checks};

#[derive(Debug)]
pub struct StatementSiteFinding {
    pub site: SqlFactSite,
    pub source: Option<Arc<str>>,
    pub finding: RuleFinding,
    pub baseline_position: Option<(usize, usize)>,
}

#[derive(Debug)]
pub struct StatementEvaluation {
    pub findings: Vec<StatementSiteFinding>,
    pub advisories: Vec<SqlObligationVerdict>,
}

pub fn evaluate_statement_file(
    root: &Path,
    file: &SqlStatementFileFacts,
    is_native: bool,
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    sources: &impl RuleSources,
) -> StatementEvaluation {
    let rel = relative_slash_path(root, &file.path);
    let source = read_language_source(sources, &file.path);
    let mut evaluation = StatementEvaluation {
        findings: Vec::new(),
        advisories: Vec::new(),
    };
    if is_native && opts.advise_unanalyzable && file.parse_failed {
        let spans = LineSpans::new(source.as_deref().unwrap_or_default());
        for (_, line) in file.parse_failure_sites() {
            evaluation.advisories.push(native_advisory(
                &opts.policy,
                &rel,
                spans.span(line),
                "native-sql-parse",
                "SQL could not be analyzed",
            ));
        }
    }
    if opts.fail_unanalyzable && file.parse_failed {
        for (site, line) in file.parse_failure_sites() {
            evaluation.findings.push(StatementSiteFinding {
                site,
                source: source.clone(),
                finding: sql_finding(
                    &rel,
                    line,
                    "SQL could not be analyzed for explicit columns",
                    "unanalyzable",
                ),
                baseline_position: None,
            });
        }
    }
    let env = StarEnv {
        root,
        opts,
        catalog,
        sources,
        is_native,
        file,
        rel: &rel,
        source: source.as_ref(),
    };
    for (select_index, select) in file.selects.iter().enumerate() {
        for (star_index, star) in select.star_projections.iter().enumerate() {
            env.scan_star(
                SqlFactSite::Star(select_index, star_index),
                star,
                false,
                &mut evaluation,
            );
        }
    }
    if opts.policy.check_returning {
        for (star_index, star) in file.returning_stars.iter().enumerate() {
            env.scan_star(
                SqlFactSite::ReturningStar(star_index),
                star,
                true,
                &mut evaluation,
            );
        }
    }
    evaluation
}

struct StarEnv<'a, S: RuleSources> {
    root: &'a Path,
    opts: &'a CompiledOptions,
    catalog: &'a SchemaCatalog,
    sources: &'a S,
    is_native: bool,
    file: &'a SqlStatementFileFacts,
    rel: &'a str,
    source: Option<&'a Arc<str>>,
}

impl<S: RuleSources> StarEnv<'_, S> {
    fn scan_star(
        &self,
        site: SqlFactSite,
        star: &SqlStarProjectionFact,
        returning: bool,
        evaluation: &mut StatementEvaluation,
    ) {
        if self
            .opts
            .policy
            .allows_whole_row(star.within_function.as_deref())
        {
            return;
        }
        let kind = if returning { "RETURNING *" } else { "SELECT *" };
        let (physical_rel, physical_source) = physical_source(
            self.root,
            self.sources,
            self.file,
            &site,
            self.rel,
            self.source,
        );
        let loc = PhysicalStarSite {
            site: &site,
            file: &physical_rel,
            source: &physical_source,
        };
        let resolved_relation =
            match resolve_star_target(star, kind, &self.opts.policy, self.catalog) {
                ResolvedStarTarget::NonTableColumn => return,
                ResolvedStarTarget::Uncertain(detail) => {
                    record_star_uncertainty(
                        self,
                        &loc,
                        star.line.max(1),
                        returning,
                        &detail,
                        evaluation,
                    );
                    return;
                }
                ResolvedStarTarget::Relation(rel) => rel,
            };
        emit_resolved_star(self, &loc, star, returning, &resolved_relation, evaluation);
    }
}

#[cfg(test)]
mod row_wildcard_tests;
#[cfg(test)]
mod tests;
