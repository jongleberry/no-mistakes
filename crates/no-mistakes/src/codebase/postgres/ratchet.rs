use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::{RatchetSqlSite, SqlGapSites};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use rayon::prelude::*;
use std::{collections::BTreeSet, path::Path};

mod advisory;
pub(crate) use advisory::{advisory_digest, call_digest, line_digest};
mod fingerprint;
mod gaps;
pub(crate) mod native;
pub(crate) use native::input_failures;
mod non_ts;
pub(crate) use fingerprint::{fingerprints, CallFingerprints};

type Span = (u32, u32);

pub(crate) fn collect(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
) -> Vec<RatchetSqlSite> {
    let mut sites: Vec<_> = facts
        .ts
        .iter()
        .collect::<Vec<_>>()
        .into_par_iter()
        .flat_map_iter(|(path, file)| {
            let postgres = file.postgres();
            let mut gaps = facts
                .baseline_sql_gaps
                .as_ref()
                .and_then(|sink| sink.gaps.get(path).map(|entry| entry.value().clone()))
                .unwrap_or_default();
            let mut proven = BTreeSet::new();
            let mut unproven = SqlGapSites::new();
            for (profile, embedded) in &postgres.embedded_sql {
                if !postgres.ratchet_profiles.contains(profile) {
                    continue;
                }
                let statements = facts
                    .postgres_statements(path, Some(profile))
                    .unwrap_or_default();
                record_queries(embedded, statements, &mut proven, &mut gaps);
                for site in embedded.ratchet_unproven.iter().flatten() {
                    record_unproven(&mut unproven, site.span, site.line, &site.recovered_sql);
                }
            }
            let max_spans: BTreeSet<_> = unproven.keys().copied().collect();
            for (span, line, text) in &postgres.sql_identifier_syntax.ratchet_members {
                if !max_spans.contains(span) {
                    record_unproven(&mut unproven, *span, *line, std::slice::from_ref(text));
                }
            }
            for (profile, rule, index) in &postgres.sql_identifier_syntax.low_applications {
                if let Ok(projection) = super::sql_identifier_syntax::statement_policy::projection(
                    facts, path, profile, rule, *index,
                ) {
                    record_queries(
                        &projection.embedded,
                        &projection.statements,
                        &mut proven,
                        &mut gaps,
                    );
                }
            }
            proven.extend(gaps.keys().copied());
            let file = relative_slash_path(root, path);
            let calls = &postgres.ratchet_calls;
            let source = (!gaps.is_empty() || !unproven.is_empty())
                .then(|| sources.read_source_path(path).ok())
                .flatten();
            let make_site = |span: Span, line, prefixes: BTreeSet<String>, unproven| {
                let call = calls.calls.get(&span).cloned().unwrap_or_else(|| {
                    crate::check_ratchet::fingerprint(
                        source
                            .as_deref()
                            .and_then(|text| text.get(span.0 as usize..span.1 as usize)),
                    )
                });
                RatchetSqlSite {
                    file: file.clone(),
                    line,
                    fingerprint: crate::check_ratchet::fingerprint(
                        std::iter::once(call).chain(prefixes),
                    ),
                    unproven,
                    exemption: calls.reasons.get(&line).cloned(),
                }
            };
            gaps.into_iter()
                .map(|(span, (line, prefixes))| make_site(span, line, prefixes, false))
                .chain(
                    unproven
                        .into_iter()
                        .filter(|(span, _)| !proven.contains(span))
                        .map(|(span, (line, prefixes))| make_site(span, line, prefixes, true)),
                )
                .collect::<Vec<_>>()
        })
        .collect();
    sites.extend(native::collect(root, facts));
    sites.extend(non_ts::collect(root, sources, facts));
    sites
}

fn record_unproven(sites: &mut SqlGapSites, span: Span, line: u32, sql: &[String]) {
    sites
        .entry(span)
        .or_insert_with(|| (line as usize, BTreeSet::new()))
        .1
        .extend(sql.iter().map(|text| fingerprint::sql_fingerprint(text)));
}

fn record_queries(
    embedded: &super::EmbeddedSqlFileFacts,
    statements: &[super::SqlStatementFileFacts],
    proven: &mut BTreeSet<Span>,
    gaps: &mut SqlGapSites,
) {
    let failed: BTreeSet<_> = statements
        .iter()
        .filter(|statement| statement.parse_failed)
        .filter_map(|statement| {
            statement
                .variant_locations
                .as_ref()
                .map(|locations| locations.call_index)
        })
        .collect();
    for (index, (call, &span)) in embedded.calls.iter().zip(&embedded.call_spans).enumerate() {
        proven.insert(span);
        if !call.is_unanalyzable() && !failed.contains(&index) {
            continue;
        }
        let (_, prefixes) = gaps
            .entry(span)
            .or_insert_with(|| (call.line.max(1) as usize, BTreeSet::new()));
        prefixes.extend(
            call.sql_text
                .iter()
                .chain(call.variants.iter().map(|variant| &variant.sql_text))
                .map(|text| fingerprint::sql_fingerprint(text)),
        );
    }
}
