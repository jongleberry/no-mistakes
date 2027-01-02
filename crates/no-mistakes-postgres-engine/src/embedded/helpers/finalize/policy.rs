//! When a hole stays a public placeholder, and where a known prefix ends.
//!
//! An identifier or value hole stays `sql_placeholder_N`, and the text after
//! it stays too. A real fragment splice (an `.append` of an unresolved
//! fragment) ends the verified prefix until the fragment is resolved.

use super::super::split::coordinate;
use super::super::summary::{ImportedSite, SiteArg};
use super::super::{sentinel, Sites};
use crate::embedded::placeholders::{internal_placeholder, publish_placeholders_with_positions};
use crate::embedded::walk::scope::has_diagnostic_leading_statement;
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use std::ops::Range;

/// Replace identifier holes, stopping at an unresolved fragment splice.
pub(super) fn publish(text: &str, sites: &Sites) -> (String, Vec<(u32, u32)>) {
    let holes = sentinel::find_all(text);
    if holes.is_empty() {
        return (text.to_string(), Vec::new());
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    for (index, (range, site)) in holes.iter().enumerate() {
        out.push_str(&text[cursor..range.start]);
        // Do not turn a pending append after a table name into an identifier
        // suffix. That would hide the table and discard later append locations.
        if sites.guarded_appends.contains(site) || fragment_gap(text, range, sites.list.get(*site))
        {
            return if has_diagnostic_leading_statement(&out) {
                publish_placeholders_with_positions(out)
            } else {
                (String::new(), Vec::new())
            };
        }
        out.push_str(&internal_placeholder(index + 1));
        cursor = range.end;
    }
    out.push_str(&text[cursor..]);
    publish_placeholders_with_positions(out)
}

fn fragment_gap(text: &str, range: &Range<usize>, site: Option<&ImportedSite>) -> bool {
    let Some(site) = site else {
        return false;
    };
    // A helper that takes the builder appends to it; it never completes a name.
    if site.args.contains(&SiteArg::Builder) {
        return true;
    }
    if site.kind == super::super::summary::SiteKind::ConstRecord
        || sentinel::in_identifier_slot(text, range.start)
        || value_operand(text, range.start)
    {
        return false;
    }
    match site.constant {
        Some(true) => true,
        // An imported name is an identifier, even outside the keyword list.
        Some(false) => false,
        // A frozen-record field stays a placeholder. A helper call splices SQL.
        None => site.member.is_none(),
    }
}

fn value_operand(text: &str, hole_start: usize) -> bool {
    text[..hole_start].trim_end().ends_with('=')
}

pub(super) fn publish_call(call: &mut EmbeddedSqlCall, sites: &Sites) {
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
    let holes = sentinel::find_all(&text);
    // An incomplete composition may never reach cross-file projection.
    // Identify the pending inputs together if no individual failure is known.
    if call.unresolved_input.is_none() {
        let names: std::collections::BTreeSet<_> = holes
            .iter()
            .filter_map(|(_, index)| sites.list.get(*index)?.input_name())
            .collect();
        if !names.is_empty() {
            call.unresolved_input = Some(names.into_iter().collect::<Vec<_>>().join(", ").into());
        }
    }
    if let Some((range, _)) = holes.first() {
        let cut = coordinate(&text, range.start);
        call.sql_source_positions
            .retain(|position| (position.sql_line, position.sql_column) < cut);
        call.recovered_placeholder_positions
            .retain(|position| *position < cut);
    }
    let (published, positions) = publish(&text, sites);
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

pub(super) fn used_sites<'a>(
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
