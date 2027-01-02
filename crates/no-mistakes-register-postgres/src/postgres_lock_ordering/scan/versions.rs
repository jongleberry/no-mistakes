use crate::CheckFactMapPostgresExt as _;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::lock_ordering::{
    findings_for_prepared_call, prepared_findings, CompiledOptions, UNPARSEABLE_TARGET,
};
use no_mistakes_postgres_rules::lock_reason::SourceWaiver;
pub(super) fn findings_for_file(
    (file, source, waivers): (&str, &str, &[SourceWaiver]),
    embedded: &crate::postgres::EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    statements: &[crate::postgres::SqlStatementFileFacts],
    dedup: &mut no_mistakes_core::codebase::rules::VariantFindingDedup,
    facts: &dyn no_mistakes_core::codebase::check_facts::SqlFactContext,
) -> anyhow::Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let mut output = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let statements = no_mistakes_core::codebase::rules::index_sql_variants(statements);
    for (call_index, original) in embedded.calls.iter().enumerate() {
        let first_finding = output.len();
        let mut unparseable = false;
        if original.variants.is_empty() {
            let prepared = statements.get(&(call_index, 0)).copied();
            if original.sql_text.is_some() && prepared.is_none() {
                return Err(anyhow::anyhow!("prepared SQL facts are missing"));
            }
            output.extend(
                findings_for_prepared_call(
                    file,
                    waivers[call_index].version(0),
                    original,
                    opts,
                    catalog,
                    prepared,
                )
                .into_iter()
                .map(|mut finding| {
                    if original.sql_text.is_none() {
                        crate::query_gap::unread(facts, embedded, call_index, finding)
                    } else {
                        if finding.target.as_deref() == Some(UNPARSEABLE_TARGET) {
                            if let Some(statement) = prepared {
                                crate::query_gap::invalid(facts, statement, &mut finding, file);
                            }
                        }
                        finding
                    }
                }),
            );
        } else {
            for (variant_index, call) in original.statement_calls().enumerate() {
                let statement = statements
                    .get(&(call_index, variant_index))
                    .copied()
                    .ok_or(anyhow::anyhow!("prepared SQL variant facts are missing"))?;
                prepared_findings(
                    file,
                    (&call, waivers[call_index].version(variant_index)),
                    statement,
                    opts,
                    catalog,
                    |site, finding| {
                        let invalid = finding.target.as_deref() == Some(UNPARSEABLE_TARGET);
                        let before = output.len();
                        dedup.push(&mut output, statement, site, Some(source), finding);
                        if invalid {
                            crate::query_gap::invalid_since(
                                facts,
                                statement,
                                file,
                                &mut output,
                                before,
                            );
                        }
                    },
                    &mut unparseable,
                );
            }
        }
        if facts.prepared().baseline_sql_gaps.is_some() {
            let removed = output
                .0
                .extract_if(first_finding.., |item| {
                    item.finding.target.as_deref() == Some(UNPARSEABLE_TARGET)
                })
                .count();
            if unparseable || removed > 0 {
                facts.prepared().record_baseline_sql_gap(
                    &embedded.path,
                    embedded.call_spans[call_index],
                    original.line,
                    (&opts.embedded, false),
                    original
                        .sql_text
                        .iter()
                        .chain(original.variants.iter().map(|variant| &variant.sql_text))
                        .map(String::as_str),
                );
            }
        }
    }
    Ok(output)
}
