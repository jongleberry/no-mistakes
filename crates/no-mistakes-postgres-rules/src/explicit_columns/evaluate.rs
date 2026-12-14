mod support;

use super::{
    executed_unresolved_star, sql_finding, star_findings, CompiledOptions, ExecutedStarContext,
};
use no_mistakes_postgres_engine::{SchemaCatalog, SqlObligationVerdict, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statements::{SqlFactSite, SqlStarProjectionFact};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_language_source, RuleSources};
use std::path::Path;
use std::sync::Arc;
use support::{native_advisory, physical_source, record_width_uncertainty, LineSpans};

pub use support::{evaluate_unanalyzable_calls, verdict_checks};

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
        let (kind, verb) = if returning {
            ("RETURNING *", "returns")
        } else {
            ("SELECT *", "reads")
        };
        let (physical_rel, physical_source) = physical_source(
            self.root,
            self.sources,
            self.file,
            &site,
            self.rel,
            self.source,
        );
        let produced = star_findings(
            &physical_rel,
            std::slice::from_ref(star),
            kind,
            verb,
            &self.opts.policy,
            self.catalog,
        );
        if produced.is_empty() {
            let emitted = record_width_uncertainty(
                self.opts,
                self.catalog,
                self.is_native,
                &site,
                star,
                returning,
                &physical_rel,
                &physical_source,
                evaluation,
            );
            if !emitted && !self.is_native {
                if let Some(advisory) = executed_unresolved_star(
                    &self.opts.policy,
                    self.catalog,
                    ExecutedStarContext {
                        rel: &physical_rel,
                        source: physical_source.as_deref(),
                        returning,
                        from_variant: self.file.variant_locations.is_some(),
                    },
                    star,
                ) {
                    evaluation.advisories.push(advisory);
                }
            }
            return;
        }
        for finding in produced {
            evaluation.findings.push(StatementSiteFinding {
                site: site.clone(),
                source: physical_source.clone(),
                finding,
                baseline_position: self
                    .is_native
                    .then_some((star.line.max(1), star.column.max(1))),
            });
        }
    }
}

#[cfg(test)]
mod tests;
