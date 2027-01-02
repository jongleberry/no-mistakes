use super::super::{Mode, GUARD_EXISTS};
use super::{
    relative_slash_path, CompiledOptions, Output, Path, SchemaCatalog, SourceStore, SqlFactContext,
    Triggers,
};
use crate::CheckFileFactsPostgresExt as _;

pub(super) fn scan_file(
    root: &Path,
    options: &CompiledOptions,
    path: &Path,
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    triggers: &Triggers<'_>,
    catalog: Option<&SchemaCatalog>,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let mut output = Output::new(options, facts);
    let embedded = facts.prepared().embedded_sql(path, &options.embedded)?;
    let statements = facts
        .prepared()
        .postgres_statements(path, Some(&options.embedded))?;
    let file = relative_slash_path(root, path);
    let source = no_mistakes_rule_kernel::source_access::read_language_source(sources, path)
        .unwrap_or_default();
    options.checked_files.insert(file.clone());
    let documented = if options.mode(GUARD_EXISTS) == Mode::Ignore {
        Default::default()
    } else {
        let postgres = facts.prepared().ts.get(path).map(|file| file.postgres());
        let helper_names = no_mistakes_postgres_engine::lock_inventory::LockHelperNames::new(
            options.lock_reason_helpers.clone(),
        );
        postgres
            .and_then(|postgres| {
                postgres.lock_reason_syntax.as_ref().map(|syntax| {
                    let spans: &[(u32, u32)] = postgres
                        .embedded_sql
                        .iter()
                        .find(|(profile, _)| profile.as_ref() == &options.embedded)
                        .map_or(&[], |(_, facts)| &facts.source_comment_spans);
                    let mut documented = no_mistakes_postgres_rules::lock_written_rows_only::scan::DocumentedRowLocks::default();
                    for marker in &options.lock_reason_markers {
                        let reason_policy = no_mistakes_postgres_rules::lock_reason::Policy {
                            marker,
                            helpers: &helper_names,
                        };
                        documented.extend(
                            no_mistakes_postgres_rules::lock_reason::documented_row_lock_variants(
                                &reason_policy,
                                path,
                                sources,
                                Some(syntax),
                                spans,
                                embedded,
                                statements,
                            ),
                        );
                    }
                    documented
                })
            })
            .unwrap_or_default()
    };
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
        no_mistakes_postgres_rules::lock_written_rows_only::scan::ScanContext {
            triggers,
            catalog,
            documented: &documented,
        },
    );
    Ok(output.into_findings())
}
