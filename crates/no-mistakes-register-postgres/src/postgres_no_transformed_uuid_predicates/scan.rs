pub(super) use super::evaluate::{finding, unknown, unknown_for_reason, unparsed};
use super::evaluate::{raw_advice, sites};
use super::evaluate::{Columns, UNOBSERVED_EXPRESSION_INDEX};
use super::{CompiledOptions, RULE_ID};
use crate::postgres::statements::SqlFactSite;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    context: &dyn SqlFactContext,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let inputs = no_mistakes_core::codebase::rules::collect_prepared_sql_inputs(
        root,
        files,
        &opts.schema,
        &opts.schema_catalog_path,
        &opts.embedded,
        Some(context),
    )?;
    let columns = Columns::new(inputs.catalog).with_transformed_joins(opts.check_transformed_joins);
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut groups = super::groups::Groups::default();
    let mut attribution =
        no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    for file in inputs.embedded {
        let rel = relative_slash_path(root, &file.path);
        if context.wants_sql_verdicts() || opts.advise_unanalyzable {
            crate::postgres::record_sql_policy_verdicts(
                crate::postgres::SqlPolicyVerdictContext {
                    facts: context,
                    embedded: file,
                    statements: context
                        .prepared()
                        .postgres_statements(&file.path, Some(&opts.embedded))?,
                },
                RULE_ID,
                &rel,
                &opts.embedded,
                &["uuid-predicates".into()],
                opts.advise_unanalyzable,
                |_, _, statement| columns.judge(&statement.transformed_column_uses),
            );
        }
        for (index, call) in file.calls.iter().enumerate() {
            if opts.fail_unanalyzable && call.is_unanalyzable() {
                findings.push(crate::query_gap::unread(
                    context,
                    file,
                    index,
                    unknown(&rel, call.line.max(1) as usize),
                ));
            }
        }
    }
    for (execution, statement) in inputs.statements.into_iter().enumerate() {
        groups.begin_projection();
        let rel = relative_slash_path(root, &statement.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &statement.path);
        let mut residuals = std::collections::BTreeMap::new();
        let before = findings.len();
        for (site, line) in statement.parse_failure_sites() {
            residuals.insert(line, "invalid-sql");
            if opts.fail_unanalyzable {
                dedup.push(
                    &mut findings,
                    statement,
                    site,
                    source.as_deref(),
                    unparsed(&rel, line),
                );
            }
        }
        crate::query_gap::invalid_since(context, statement, &rel, &mut findings, before);
        for (index, use_) in statement.transformed_column_uses.iter().enumerate() {
            match columns.resolve(use_) {
                Ok((table, true)) => {
                    let mut mapped = no_mistakes_core::codebase::rules::PostgresFindings::default();
                    attribution.push_attributed(
                        &mut mapped,
                        statement,
                        SqlFactSite::TransformedColumn(index),
                        source.as_deref(),
                        finding(&rel, table, use_),
                    );
                    for located in mapped {
                        groups.push(
                            sites::project(root, statement, index, execution, use_),
                            located,
                        );
                    }
                }
                Err(reason) => {
                    residuals.entry(use_.line).or_insert(reason.code());
                    if opts.fail_unanalyzable && reason.code() != UNOBSERVED_EXPRESSION_INDEX {
                        dedup.push(
                            &mut findings,
                            statement,
                            SqlFactSite::TransformedColumn(index),
                            source.as_deref(),
                            unknown_for_reason(&rel, use_.line, reason.code()),
                        );
                    }
                }
                _ => {}
            }
        }
        if opts.advise_unanalyzable && rel.ends_with(".sql") {
            let advice = raw_advice::RawSqlAdvice::new(source.as_deref().unwrap_or_default());
            for (line, reason) in residuals {
                context.record_sql_advisory(advice.verdict(opts, &rel, line, reason));
            }
        }
    }
    findings.extend(groups.finish(root, sources));
    findings.sort();
    Ok(findings)
}
