use super::{lookup_inserts, CompiledOptions};
use crate::postgres::EmbeddedSqlFileFacts;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::rules::PostgresFindings;
pub(super) fn record(
    opts: &CompiledOptions,
    prepared: &CheckFactMap,
    file: &EmbeddedSqlFileFacts,
    rel: &str,
    findings: &mut PostgresFindings,
) -> anyhow::Result<()> {
    if opts.shapes.lookup_insert_before_read {
        let statements = prepared.postgres_statements(&file.path, Some(&opts.embedded))?;
        findings.extend(lookup_inserts::findings(
            &opts.lookup_tables,
            statements,
            file,
            rel,
        ));
    }
    Ok(())
}
