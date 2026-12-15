use super::{lookup_inserts, CompiledOptions};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::EmbeddedSqlFileFacts;
use crate::codebase::rules::PostgresFindings;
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
