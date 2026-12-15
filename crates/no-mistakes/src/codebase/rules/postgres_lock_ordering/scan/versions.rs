use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::lock_ordering::{
    findings_for_prepared_call, prepared_findings, CompiledOptions, UNPARSEABLE_TARGET,
};
pub(super) fn findings_for_file(
    (file, source): (&str, &str),
    embedded: &crate::codebase::postgres::EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    statements: &[crate::codebase::postgres::SqlStatementFileFacts],
    dedup: &mut crate::codebase::rules::VariantFindingDedup,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let mut output = crate::codebase::rules::PostgresFindings::default();
    let statements = crate::codebase::rules::index_sql_variants(statements);
    for (call_index, original) in embedded.calls.iter().enumerate() {
        let first_finding = output.len();
        let mut unparseable = false;
        if original.variants.is_empty() {
            let prepared = statements.get(&(call_index, 0)).copied();
            if original.sql_text.is_some() && prepared.is_none() {
                return Err(anyhow::anyhow!("prepared SQL facts are missing"));
            }
            output.extend(findings_for_prepared_call(
                file,
                source,
                original,
                opts,
                catalog,
                prepared,
                Some((
                    embedded.call_spans[call_index].0,
                    &embedded.source_comment_spans,
                )),
            ));
        } else {
            for (variant_index, call) in original.statement_calls().enumerate() {
                let statement = statements
                    .get(&(call_index, variant_index))
                    .copied()
                    .ok_or(anyhow::anyhow!("prepared SQL variant facts are missing"))?;
                prepared_findings(
                    (file, source),
                    (
                        &call,
                        embedded.call_spans[call_index].0,
                        &embedded.source_comment_spans,
                    ),
                    statement,
                    opts,
                    catalog,
                    |site, finding| dedup.push(&mut output, statement, site, Some(source), finding),
                    &mut unparseable,
                );
            }
        }
        if facts.baseline_sql_gaps.is_some() {
            let removed = output
                .0
                .extract_if(first_finding.., |item| {
                    item.finding.target.as_deref() == Some(UNPARSEABLE_TARGET)
                })
                .count();
            if unparseable || removed > 0 {
                facts.record_baseline_sql_gap(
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
