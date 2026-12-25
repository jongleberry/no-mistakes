use super::sentinel;
use super::split::coordinate;
use super::summary::{ImportedSite, PendingImportedSql};
use crate::embedded::relative::PendingRelativeCall;
use crate::embedded::EmbeddedSqlVariant;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind, QueryStart};
use std::collections::BTreeMap;

mod policy;
pub(crate) mod starts;

pub(crate) struct Walked<'a> {
    pub(crate) calls: &'a mut [EmbeddedSqlCall],
    pub(crate) call_spans: &'a [(u32, u32)],
    pub(crate) pending_calls: &'a mut [PendingRelativeCall],
    pub(crate) pending_spans: &'a BTreeMap<u32, (u32, u32)>,
    pub(crate) query_starts: &'a mut crate::fx::FxHashMap<(u32, u32), Vec<QueryStart>>,
    pub(crate) fragment_variants: &'a mut [Vec<EmbeddedSqlVariant>],
}

pub(crate) fn finalize(
    walked: Walked<'_>,
    sites: &[ImportedSite],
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
    sites: &[ImportedSite],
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
        && template_sites_are_constants(call, sites);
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
    publish_call(call, sites);
    if !complete {
        return None;
    }
    let texts = template
        .sql_text
        .iter()
        .chain(template.variants.iter().map(|variant| &variant.sql_text));
    let sites = used_sites(texts, sites)?;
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

fn publish_call(call: &mut EmbeddedSqlCall, sites: &[ImportedSite]) {
    let source = call.sql_text.take().or_else(|| {
        let variant = call.variants.first_mut()?;
        call.sql_source_positions = std::mem::take(&mut variant.sql_source_positions);
        call.recovered_placeholder_positions =
            std::mem::take(&mut variant.recovered_placeholder_positions);
        Some(std::mem::take(&mut variant.sql_text))
    });
    call.variants.clear();
    call.kind = EmbeddedSqlKind::Dynamic;
    let Some(text) = source else {
        call.sql_text = None;
        return;
    };
    if let Some((range, _)) = sentinel::find_all(&text).first() {
        let cut = coordinate(&text, range.start);
        call.sql_source_positions
            .retain(|position| (position.sql_line, position.sql_column) < cut);
        call.recovered_placeholder_positions
            .retain(|position| *position < cut);
    }
    let (published, positions) = policy::publish(&text, sites);
    call.sql_text = Some(published).filter(|text| {
        let trimmed = text.trim();
        !trimmed.is_empty() && !placeholder_only(trimmed)
    });
    if call.sql_text.is_some() {
        call.recovered_placeholder_positions.extend(positions);
    } else {
        call.recovered_placeholder_positions.clear();
    }
}

/// A helper call with no surrounding statement is not public SQL.
fn placeholder_only(text: &str) -> bool {
    let mut rest = text;
    while let Some(stripped) = rest.strip_prefix("sql_placeholder_") {
        let digits = stripped.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return false;
        }
        rest = stripped[digits..].trim_start();
        if rest.is_empty() {
            return true;
        }
    }
    false
}

fn used_sites<'a>(
    texts: impl Iterator<Item = &'a String>,
    sites: &[ImportedSite],
) -> Option<Vec<(usize, ImportedSite)>> {
    let mut used = Vec::new();
    for text in texts {
        for (_, index) in sentinel::find_all(text) {
            if used.iter().all(|(seen, _)| *seen != index) {
                used.push((index, sites.get(index)?.clone()));
            }
        }
    }
    Some(used)
}
