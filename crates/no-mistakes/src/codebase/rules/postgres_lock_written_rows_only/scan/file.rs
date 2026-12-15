use super::{Path, CompiledOptions, SourceStore, SqlFactContext, triggers, SchemaCatalog, Output, relative_slash_path, Mode, CHECKS, statements, statement_checks, sequences, ddl, settings, writes, Site, rows, BTreeMap, BTreeSet};

pub(super) fn scan_file(
    root: &Path,
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    triggers: &Triggers<'_>,
    catalog: Option<&SchemaCatalog>,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let mut output = Output::new(options, facts);
    let embedded = facts.prepared().embedded_sql(path, &options.embedded)?;
    let statements = facts
        .prepared()
        .postgres_statements(path, Some(&options.embedded))?;
    let file = relative_slash_path(root, path);
    let source = super::super::super::read_language_source(sources, path).unwrap_or_default();
    options.checked_files.insert(file.clone());
    let sites = facts
        .prepared()
        .ts
        .get(path)
        .into_iter()
        .flat_map(|file| file.ts.call_owners.iter())
        .map(
            |site| no_mistakes_postgres_rules::lock_written_rows_only::annotation::CallerSite {
                call_offset: site.call_offset,
                caller_name: site.caller.as_str(),
                caller_offset: site.caller_offset,
                direct: site.direct,
            },
        );
    no_mistakes_postgres_rules::lock_written_rows_only::scan::evaluate(
        &mut output,
        (&file, &source),
        embedded,
        statements,
        sites,
        &options.embedded,
        (triggers, catalog),
    );
    Ok(output.into_findings())
}
