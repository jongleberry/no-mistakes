use super::options::CompiledOptions;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::ts_source::SourceStore;
use anyhow::Result;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_rules::lock_reason::{
    findings::{unanalyzable_finding, FileOutcome},
    TypeScriptFile,
};
use std::path::Path;

pub(super) fn scan(
    options: &CompiledOptions,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> Result<FileOutcome> {
    let prepared = facts.prepared();
    let embedded = facts.embedded_sql(path, &options.embedded);
    let parse_failed = prepared
        .postgres()
        .embedded_parse_failures
        .iter()
        .any(|failure| failure.path == path);
    let (Ok(embedded), false) = (embedded, parse_failed) else {
        let mut out = FileOutcome::default();
        out.unanalyzable.push(unanalyzable_finding(
            rel,
            1,
            "Rust source could not be analyzed",
        ));
        return Ok(out);
    };
    let rust = embedded.rust.clone().unwrap_or_default();
    // Rust has no function scopes to inherit a reason across: only statement
    // ranges, so a reason covers the whole (possibly wrapped) statement it
    // precedes or trails, but never a sibling arm, branch or argument.
    let syntax = LockReasonSyntax {
        semicolons: rust.semicolons,
        statements: rust.statements,
        block_opens: rust.block_opens,
        siblings: rust.siblings,
        ..Default::default()
    };
    let input = TypeScriptFile {
        path,
        sources,
        syntax: Some(&syntax),
        spans: &embedded.source_comment_spans,
        embedded: Some((embedded, facts.postgres_statements(path, Some(&options.embedded))?)),
    };
    let calls = rust
        .call_sites
        .iter()
        .map(|call| (call.callee.as_str(), call.line as usize, call.offset));
    Ok(input.check(&options.policy(), rel, calls, |_, _| {}))
}
