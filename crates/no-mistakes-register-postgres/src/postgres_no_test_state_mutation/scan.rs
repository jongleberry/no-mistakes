use super::{CompiledOptions, RULE_ID};
use crate::postgres::SqlBranchJudgment;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_postgres_rules::no_test_state_mutation::{evaluate, unknown, unparsed, violates};
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    options: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
    for path in files {
        let rel = relative_slash_path(root, path);
        let embedded = facts.embedded_sql(path, &options.policy.embedded)?;
        let statements = facts.postgres_statements(path, Some(&options.policy.embedded))?;
        if facts.wants_sql_verdicts() {
            crate::postgres::record_sql_policy_verdicts(
                crate::postgres::SqlPolicyVerdictContext {
                    facts,
                    embedded,
                    statements,
                },
                RULE_ID,
                &rel,
                &options.policy.embedded,
                &["test-state-mutation".to_string()],
                options.policy.advise_unanalyzable,
                |_, _, statement| {
                    if violates(statement) {
                        SqlBranchJudgment::violation(true)
                    } else {
                        SqlBranchJudgment::clear()
                    }
                },
            );
        }
        if options.policy.fail_unanalyzable {
            let mut projected = statements.iter();
            for (index, call) in embedded.calls.iter().enumerate() {
                let mut known_mutation = false;
                for branch in call.statement_calls() {
                    if branch.sql_text.is_some() {
                        known_mutation |= projected.next().is_some_and(violates);
                    }
                }
                if call.is_unanalyzable() && !known_mutation {
                    findings.push(crate::query_gap::unread(
                        facts,
                        embedded,
                        index,
                        unknown(&rel, call.line as usize),
                    ));
                }
            }
        }
        let source = no_mistakes_rule_kernel::source_access::read_language_source(sources, path);
        for statement in statements {
            if options.policy.fail_unanalyzable && !violates(statement) {
                let before = findings.len();
                for (site, line) in statement.parse_failure_sites() {
                    dedup.push(
                        &mut findings,
                        statement,
                        site,
                        source.as_deref(),
                        unparsed(&rel, line),
                    );
                }
                crate::query_gap::invalid_since(facts, statement, &rel, &mut findings, before);
            }
            evaluate(&rel, statement, |site, finding| {
                dedup.push(&mut findings, statement, site, source.as_deref(), finding);
            });
        }
    }
    findings.sort();
    Ok(findings)
}
