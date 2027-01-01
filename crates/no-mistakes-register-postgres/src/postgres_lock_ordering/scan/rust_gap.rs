use super::RULE_ID;
use crate::native_sql_advice::NativeSqlAdvice;
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_postgres_rules::lock_ordering::CompiledOptions;
use std::path::Path;

/// A selected Rust SQLx file whose SQL facts are missing, or whose source did
/// not parse, cannot be checked. `unanalyzableSql` decides what that costs, as
/// it does for dynamic SQL: `fail` (default) reports an error, `advise` records
/// an advisory and `ignore` drops it. Returns whether the file was a gap, so
/// the caller skips it.
pub(super) fn handle(
    facts: &dyn SqlFactContext,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    path: &Path,
    opts: &CompiledOptions,
    rel: &str,
    findings: &mut no_mistakes_core::codebase::rules::PostgresFindings,
) -> bool {
    let prepared = facts.prepared();
    let missing = prepared.embedded_sql(path, &opts.embedded).is_err();
    let failed = prepared
        .postgres()
        .embedded_parse_failures
        .iter()
        .any(|failure| failure.path == path);
    if !(missing || failed) {
        return false;
    }
    if opts.fail_unanalyzable {
        findings.push(no_mistakes_rule_kernel::finding::RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: 1,
            message: format!(
                "{rel} is a selected Rust SQLx file and could not be analyzed for lock ordering: its SQL facts were not prepared or its source did not parse."
            ),
            import: None,
            target: Some("unanalyzable".to_string()),
        });
    } else if opts.advise_unanalyzable {
        let source = no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
            .unwrap_or_default();
        NativeSqlAdvice::new(&source).record_subcheck(
            &crate::native_sql_advice::CoreAdvisorySink(facts),
            RULE_ID,
            &opts.embedded,
            rel,
            1,
            (
                "rust-source",
                no_mistakes_postgres_engine::SqlResidualReason::RustSourceNotAnalyzed.code(),
            ),
        );
    }
    true
}
