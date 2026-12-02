use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::{RatchetSqlSite, SqlGapSites};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use rayon::prelude::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

mod fingerprint;
mod gaps;
pub(crate) mod native;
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
                .and_then(|sink| sink.get(path).map(|entry| entry.value().clone()))
                .unwrap_or_default();
            let mut proven = BTreeSet::new();
            let mut unproven = BTreeMap::new();
            for (profile, embedded) in &postgres.embedded_sql {
                if !postgres.ratchet_profiles.contains(profile) {
                    continue;
                }
                let statements = facts
                    .postgres_statements(path, Some(profile))
                    .unwrap_or_default();
                record_queries(embedded, statements, &mut proven, &mut gaps);
                unproven.extend(
                    embedded
                        .ratchet_unproven
                        .iter()
                        .flatten()
                        .map(|site| (site.span, site.line as usize)),
                );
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
                        .map(|(span, line)| make_site(span, line, BTreeSet::new(), true)),
                )
                .collect::<Vec<_>>()
        })
        .collect();
    sites.extend(native::collect(root, facts));
    sites.extend(non_ts::collect(root, sources, facts));
    sites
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

pub(crate) fn advisory_digest(
    root: &Path,
    facts: &CheckFactMap,
    verdict: &super::SqlObligationVerdict,
) -> Option<String> {
    let path = root.join(&verdict.file);
    let embedded = facts.embedded_sql(&path, &verdict.profile).ok();
    let call = embedded.and_then(|file| {
        let index = file
            .call_spans
            .iter()
            .position(|span| *span == verdict.span)
            .or_else(|| {
                file.call_spans
                    .iter()
                    .enumerate()
                    .filter(|(_, span)| span.0 < verdict.span.1 && span.1 > verdict.span.0)
                    .min_by_key(|(_, span)| span.1.saturating_sub(span.0))
                    .map(|(index, _)| index)
            })?;
        Some((file.call_spans[index], &file.calls[index]))
    });
    let span = call.map_or(verdict.span, |(span, _)| span);
    let call_digest = facts
        .ts
        .get(&path)
        .and_then(|file| file.postgres().ratchet_calls.calls.get(&span));
    let sql: BTreeSet<_> = call
        .into_iter()
        .flat_map(|(_, call)| {
            call.sql_text
                .iter()
                .chain(call.variants.iter().map(|variant| &variant.sql_text))
        })
        .chain(verdict.known_prefix.iter())
        .map(|text| fingerprint::sql_fingerprint(text))
        .collect();
    if call_digest.is_none() && sql.is_empty() {
        return None;
    }
    Some(crate::check_ratchet::fingerprint(
        call_digest
            .iter()
            .map(|digest| digest.as_str())
            .chain(sql.iter().map(String::as_str)),
    ))
}
