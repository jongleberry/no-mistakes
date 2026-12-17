use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::required_predicates as evaluator;
use std::path::Path;

use super::super::{Policy, RULE_ID};

pub(super) fn append_unrecoverable_embedded(
    root: &Path,
    embedded: &[&crate::codebase::postgres::EmbeddedSqlFileFacts],
    context: &dyn SqlFactContext,
    findings: &mut crate::codebase::rules::PostgresFindings,
) {
    for file in embedded {
        let rel = relative_slash_path(root, &file.path);
        for call in file.calls.iter().filter(|call| call.is_unanalyzable()) {
            findings.push(evaluator::sql_finding(
                &rel,
                call.line.max(1) as usize,
                &context.sql_unanalyzable_message(
                    "executed SQL is not statically recoverable for required predicates",
                ),
                Some("unanalyzable"),
                None,
            ));
        }
    }
}

pub(super) fn apply_uncertainty(
    context: &dyn SqlFactContext,
    opts: &Policy,
    file: &str,
    source: &str,
    advice: Option<
        &std::cell::OnceCell<crate::codebase::rules::native_sql_advice::NativeSqlAdvice>,
    >,
    subcheck: &str,
    finding: &mut no_mistakes_rule_kernel::finding::RuleFinding,
) -> bool {
    if let Some(advice) = advice {
        advice
            .get_or_init(|| crate::codebase::rules::native_sql_advice::NativeSqlAdvice::new(source))
            .record_subcheck(
                context,
                RULE_ID,
                &opts.embedded,
                file,
                finding.line,
                (subcheck, "unknown-relation-owner"),
            );
    }
    if !opts.fail_unanalyzable {
        return false;
    }
    finding.message = format!(
        "{file}:{}: could not prove which relation the predicate constrains for {subcheck} (unknown-relation-owner)",
        finding.line,
    );
    finding.target = Some("unanalyzable".into());
    true
}
