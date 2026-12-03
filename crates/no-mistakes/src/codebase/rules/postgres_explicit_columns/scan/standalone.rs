use super::{CompiledOptions, SchemaCatalog, SqlStarProjectionFact, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::rules::native_sql_advice::NativeSqlAdvice;
use no_mistakes_postgres_rules::explicit_columns::{fragment_uncertainty, sql_finding};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn width_uncertainty(
    facts: &dyn SqlFactContext,
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    file: &str,
    source: Option<&str>,
    star: &SqlStarProjectionFact,
    returning: bool,
) -> Option<RuleFinding> {
    if star.within_function.as_ref().is_some_and(|name| {
        opts.policy.whole_row_functions
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(name))
    }) {
        return None;
    }
    let kind = if returning { "RETURNING *" } else { "SELECT *" };
    let detail = fragment_uncertainty(catalog, &star.relation, opts.policy.max_columns, kind)?;
    if !detail.starts_with("unknown-relation-width:") {
        return None;
    }
    if opts.advise_unanalyzable {
        let subcheck = if returning {
            "returning-star"
        } else {
            "select-star"
        };
        NativeSqlAdvice::new(source.unwrap_or_default()).record_subcheck(
            facts,
            RULE_ID,
            &opts.policy.embedded,
            file,
            star.line.max(1),
            (subcheck, &detail),
        );
    }
    opts.fail_unanalyzable
        .then(|| sql_finding(file, star.line.max(1), &detail, "unanalyzable"))
}

pub(super) fn scan_calls(
    root: &std::path::Path,
    opts: &CompiledOptions,
    embedded: &[&crate::codebase::postgres::EmbeddedSqlFileFacts],
    facts: &dyn SqlFactContext,
    findings: &mut crate::codebase::rules::PostgresFindings,
) {
    for file in embedded {
        let rel = crate::codebase::ts_source::relative_slash_path(root, &file.path);
        for call in &file.calls {
            if opts.fail_unanalyzable && call.is_unanalyzable() {
                findings.push(sql_finding(
                    &rel,
                    call.line.max(1) as usize,
                    &facts.sql_unanalyzable_message(
                        "executed SQL is not statically recoverable for explicit columns",
                    ),
                    "unanalyzable",
                ));
            }
        }
    }
}

pub(super) fn parse_advice(
    facts: &dyn SqlFactContext,
    opts: &CompiledOptions,
    file: &str,
    source: Option<&str>,
    statements: &crate::codebase::postgres::SqlStatementFileFacts,
) {
    if opts.advise_unanalyzable {
        crate::codebase::rules::native_sql_advice::record_parse_failures(
            facts,
            RULE_ID,
            &opts.policy.embedded,
            file,
            source.unwrap_or_default(),
            statements,
        );
    }
}
