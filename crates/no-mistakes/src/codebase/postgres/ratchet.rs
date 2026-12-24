use crate::check_ratchet::profile_id;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::{RatchetSqlSite, SqlGapSite, SqlGapSites};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::source_access::reread_source;
use rayon::prelude::*;
use std::{collections::BTreeSet, path::Path};

mod advisory;
pub(crate) use advisory::{advisory_digest, call_digest, line_digest};
mod fingerprint;
mod gaps;
pub(crate) mod native;
pub(crate) use native::input_failures;
mod non_ts;
pub(crate) use fingerprint::{fingerprints, sql_fingerprint, CallFingerprints};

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
            let mut uncertain = BTreeSet::new();
            for (profile, embedded) in &postgres.embedded_sql {
                let Some(&(full, independent)) = postgres.ratchet_profiles.get(profile) else {
                    continue;
                };
                let statements = full.then(|| {
                    facts
                        .postgres_statements(path, Some(profile))
                        .unwrap_or_default()
                });
                let profile = if full {
                    profile_id(profile, false)
                } else {
                    crate::check_ratchet::annotation_head_profile_id(profile)
                };
                if let Some(statements) = statements {
                    record_queries(
                        embedded,
                        statements,
                        &mut proven,
                        &mut gaps,
                        (&profile, independent),
                    );
                } else {
                    proven.extend(embedded.call_spans.iter().copied());
                }
                for site in embedded.ratchet_unproven.iter().flatten() {
                    if site.ratchet_only && site.recovered_sql.is_empty() {
                        uncertain.insert(site.span);
                    }
                    record_unproven(&mut unproven, site.span, site.line, &site.recovered_sql)
                        .analysis_profiles
                        .insert(profile.clone());
                }
            }
            let max_spans: BTreeSet<_> = unproven.keys().copied().collect();
            let syntax = &postgres.sql_identifier_syntax;
            let low_profiles: BTreeSet<_> = syntax
                .low_applications
                .iter()
                .map(|(profile, _, _)| profile_id(profile, true))
                .collect();
            for &(span, line) in &syntax.initializer_members {
                let site = record_unproven(&mut unproven, span, line, &[]);
                site.analysis_profiles.extend(low_profiles.iter().cloned());
            }
            for (span, line, text) in &syntax.ratchet_members {
                if text.is_none() {
                    uncertain.insert(*span);
                }
                let sql = text.as_slice();
                let sql = if max_spans.contains(span) { &[] } else { sql };
                let site = record_unproven(&mut unproven, *span, *line, sql);
                site.analysis_profiles.extend(low_profiles.iter().cloned());
            }
            for (profile, rule, index) in &syntax.low_applications {
                if let Ok(projection) = super::sql_identifier_syntax::statement_policy::projection(
                    facts, path, profile, rule, *index,
                ) {
                    record_queries(
                        &projection.embedded,
                        &projection.statements,
                        &mut proven,
                        &mut gaps,
                        (&profile_id(profile, true), true),
                    );
                }
            }
            proven.extend(gaps.keys().copied());
            let file = relative_slash_path(root, path);
            let calls = &postgres.ratchet_calls;
            let source = (!gaps.is_empty() || !unproven.is_empty())
                .then(|| reread_source(sources, path))
                .flatten();
            let make_site = |span: Span, mut site: SqlGapSite, unproven| {
                let call = calls.calls.get(&span).cloned().unwrap_or_else(|| {
                    crate::check_ratchet::fingerprint(
                        source
                            .as_deref()
                            .and_then(|text| text.get(span.0 as usize..span.1 as usize)),
                    )
                });
                let exemption = calls
                    .reasons
                    .get(&span)
                    .cloned()
                    .or_else(|| site.take_rule_exemption());
                RatchetSqlSite {
                    file: file.clone(),
                    line: site.line,
                    analysis_profiles: site.analysis_profiles,
                    fingerprint: crate::check_ratchet::fingerprint(
                        std::iter::once(call).chain(site.prefixes),
                    ),
                    unproven,
                    uncertain: unproven && uncertain.contains(&span),
                    exemption,
                }
            };
            gaps.into_iter()
                .map(|(span, site)| make_site(span, site, false))
                .chain(
                    unproven
                        .into_iter()
                        .filter(|(span, _)| !proven.contains(span))
                        .map(|(span, site)| make_site(span, site, true)),
                )
                .collect::<Vec<_>>()
        })
        .collect();
    sites.extend(native::collect(root, facts));
    sites.extend(non_ts::collect(root, sources, facts));
    sites
}

fn record_unproven<'a>(
    sites: &'a mut SqlGapSites,
    span: Span,
    line: u32,
    sql: &[String],
) -> &'a mut SqlGapSite {
    let site = sites.entry(span).or_insert_with(|| SqlGapSite::new(line));
    site.prefixes
        .extend(sql.iter().map(|text| fingerprint::sql_fingerprint(text)));
    site
}

fn record_queries(
    embedded: &super::EmbeddedSqlFileFacts,
    statements: &[super::SqlStatementFileFacts],
    proven: &mut BTreeSet<Span>,
    gaps: &mut SqlGapSites,
    (profile, independent): (&str, bool),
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
        let site = gaps
            .entry(span)
            .or_insert_with(|| SqlGapSite::new(call.line));
        site.has_unexempted_producer |= independent || !site.analysis_profiles.contains(profile);
        site.analysis_profiles.insert(profile.to_owned());
        site.prefixes.extend(
            call.sql_text
                .iter()
                .chain(call.variants.iter().map(|variant| &variant.sql_text))
                .map(|text| fingerprint::sql_fingerprint(text)),
        );
    }
}
