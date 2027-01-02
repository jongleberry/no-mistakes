use super::summary::{ImportedSite, PendingImportedSql, SiteKind};
use super::{sentinel, Sites};
use crate::embedded::relative::PendingRelativeCall;
use crate::embedded::EmbeddedSqlVariant;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlFragment, EmbeddedSqlKind, QueryStart};
use std::collections::BTreeMap;

mod fragments;
mod policy;
pub(crate) mod starts;

pub(crate) struct Walked<'a> {
    pub(crate) calls: &'a mut [EmbeddedSqlCall],
    pub(crate) call_spans: &'a [(u32, u32)],
    pub(crate) pending_calls: &'a mut [PendingRelativeCall],
    pub(crate) pending_spans: &'a BTreeMap<u32, (u32, u32)>,
    pub(crate) query_starts: &'a mut crate::fx::FxHashMap<(u32, u32), Vec<QueryStart>>,
    pub(crate) fragments: &'a mut [EmbeddedSqlFragment],
    pub(crate) fragment_variants: &'a mut [Vec<EmbeddedSqlVariant>],
}

pub(crate) fn finalize(
    walked: Walked<'_>,
    sites: &Sites,
    groups: &crate::fx::FxHashMap<usize, u32>,
) -> Vec<PendingImportedSql> {
    let mut pending = Vec::new();
    let mut note_starts = |call: &EmbeddedSqlCall, span: (u32, u32)| {
        if let Some(starts) = starts::every_start(call) {
            walked.query_starts.entry(span).or_insert(starts);
        }
    };
    for (call, span) in walked.calls.iter_mut().zip(walked.call_spans) {
        note_starts(call, *span);
        pending.extend(take_pending(call, *span, sites, groups));
    }
    for relative in walked.pending_calls.iter_mut() {
        if let Some(&span) = walked.pending_spans.get(&relative.seq) {
            note_starts(&relative.call, span);
            pending.extend(take_pending(&mut relative.call, span, sites, groups));
        }
    }
    for fragment in walked.fragments.iter_mut() {
        fragments::mediate_returned(fragment);
    }
    for variants in walked.fragment_variants.iter_mut() {
        if variants
            .iter()
            .any(|variant| sentinel::contains(&variant.sql_text))
        {
            variants.clear();
        }
    }
    pending
}

/// Every marker in the call's texts is an imported constant hole, never an
/// imported helper's own SQL.
fn template_sites_are_constants(call: &EmbeddedSqlCall, sites: &[ImportedSite]) -> bool {
    let indices: Vec<usize> = call
        .sql_text
        .iter()
        .chain(call.variants.iter().map(|variant| &variant.sql_text))
        .flat_map(|text| sentinel::find_all(text))
        .map(|(_, index)| index)
        .collect();
    !indices.is_empty()
        && indices.iter().all(|index| {
            sites
                .get(*index)
                .is_some_and(|site| site.kind == crate::embedded::helpers::SiteKind::ConstantHole)
        })
}

pub(crate) fn take_pending(
    call: &mut EmbeddedSqlCall,
    span: (u32, u32),
    sites: &Sites,
    groups: &crate::fx::FxHashMap<usize, u32>,
) -> Option<PendingImportedSql> {
    let in_text = call.sql_text.as_deref().is_some_and(sentinel::contains);
    let in_variants = call
        .variants
        .iter()
        .any(|variant| sentinel::contains(&variant.sql_text));
    if !in_text && !in_variants {
        return None;
    }
    // A straight-line append already has the statement walk's complete
    // text. Its alternative uses a different site for the freshness proof,
    // so it cannot mirror the original hole. Keep the original projection.
    if in_text
        && call.kind == EmbeddedSqlKind::Composed
        && call.variants.len() == 1
        && !call.variants_truncated()
        && sentinel::find_all(&call.variants[0].sql_text)
            .iter()
            .any(|(_, index)| {
                sites
                    .list
                    .get(*index)
                    .is_some_and(|site| site.kind == SiteKind::BoundReturn)
            })
    {
        call.variants.clear();
    }
    // A deterministic singleton mirrors complete SQL in both representations.
    // Keep only the variant: splice fills variants and otherwise clones raw SQL.
    let singleton = in_text
        && call.kind != EmbeddedSqlKind::Dynamic
        && call.variants.len() == 1
        && !call.variants_truncated()
        && call.sql_text.as_deref() == Some(call.variants[0].sql_text.as_str());
    // A dynamic builder with a choice of complete alternatives is read through
    // those alternatives when every marker decides an imported constant: the
    // projection's value-or-fragment answer is uniform, so the splice must not
    // be withheld. A helper's own SQL stays conservative, because a mutable
    // builder outcome cannot stand for the whole builder.
    let dynamic_variants = call.kind == EmbeddedSqlKind::Dynamic
        && call.variants.len() > 1
        && !call.variants_truncated()
        && in_variants
        && template_sites_are_constants(call, &sites.list);
    let complete = if call.variants.is_empty() {
        in_text && call.kind != EmbeddedSqlKind::Dynamic
    } else {
        !in_text || singleton || dynamic_variants
    };
    let mut template = call.clone();
    if singleton {
        template.sql_text = None;
        template.sql_source_positions.clear();
        template.recovered_placeholder_positions.clear();
    }
    policy::publish_call(call, sites);
    if !complete {
        return None;
    }
    let texts = template
        .sql_text
        .iter()
        .chain(template.variants.iter().map(|variant| &variant.sql_text));
    let sites = policy::used_sites(texts, &sites.list)?;
    let correlation = groups
        .iter()
        .filter(|(index, _)| sites.iter().any(|(seen, _)| seen == *index))
        .map(|(index, group)| (*index, *group))
        .collect();
    Some(PendingImportedSql {
        span,
        arm: None,
        template,
        sites,
        correlation,
    })
}
