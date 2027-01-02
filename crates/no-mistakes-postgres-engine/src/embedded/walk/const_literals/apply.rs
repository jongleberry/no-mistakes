use super::LiteralObjects;
use crate::embedded::source_positions::replace;
use crate::embedded::{
    EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlSourcePosition, EmbeddedSqlVariant, QueryArm,
    QueryStart,
};
mod rewrite;
use rewrite::rewrite;

struct Outcome {
    sql: String,
    placeholders: Vec<(u32, u32)>,
    poisoned_position: Option<(u32, u32)>,
    spliced: Vec<Spliced>,
}

/// One marker that `rewrite` replaced: its SQL coordinate once earlier markers
/// are replaced, its width, and the text now in its place.
struct Spliced {
    at: (u32, u32),
    width: u32,
    text: String,
}

fn move_positions(
    spliced: &[Spliced],
    positions: &mut Vec<EmbeddedSqlSourcePosition>,
    first_line: u32,
) {
    for splice in spliced {
        replace(positions, first_line, splice.at, splice.width, &splice.text);
    }
}

pub(super) fn apply_call(objects: &LiteralObjects, call: &mut EmbeddedSqlCall) {
    call.bound_value_origins
        .retain(|(_, _, identity)| !objects.stable_members.poisoned(*identity));
    let first_line = match call.kind {
        EmbeddedSqlKind::Inline => call.line,
        _ => call.declaration_line.unwrap_or(call.line),
    };
    let already_dynamic = call.kind == EmbeddedSqlKind::Dynamic;
    let poisoned_self = apply_optional(
        objects,
        &mut call.sql_text,
        &mut call.sql_source_positions,
        &mut call.recovered_placeholder_positions,
        first_line,
    );
    call.poisoned_member |= poisoned_self.is_some();
    if let Some(pos) = poisoned_self.filter(|_| !already_dynamic) {
        call.poisoned_member_position = earliest(call.poisoned_member_position, pos);
    }
    let mut poisoned = poisoned_self.is_some();
    for variant in &mut call.variants {
        poisoned |= apply_variant(objects, variant);
    }
    if poisoned {
        // A poisoned member keeps the proved statement and falls back to the
        // placeholder the interpolation would have been. It must not become a
        // blank dynamic call, and it must not stay a confident splice.
        call.kind = EmbeddedSqlKind::Dynamic;
    }
    sync_closed_singleton(call);
}
fn sync_closed_singleton(call: &mut EmbeddedSqlCall) {
    let [variant] = call.variants.as_slice() else {
        return;
    };
    if call.kind != EmbeddedSqlKind::Dynamic
        || !variant.closed_domain
        || variant.variants_truncated
        || variant.sql_text.contains('\0')
        || crate::embedded::helpers::sentinel::contains(&variant.sql_text)
    {
        return;
    }
    call.sql_text = Some(variant.sql_text.clone());
    call.sql_source_positions = variant.sql_source_positions.clone();
    call.sql_source_offsets = variant.sql_source_offsets.clone();
    call.recovered_placeholder_positions = variant.recovered_placeholder_positions.clone();
    call.poisoned_member_position = variant.poisoned_member_position;
}

pub(super) fn apply_variant(objects: &LiteralObjects, variant: &mut EmbeddedSqlVariant) -> bool {
    let Some(outcome) = rewrite(
        objects,
        &variant.sql_text,
        &variant.recovered_placeholder_positions,
    ) else {
        return false;
    };
    let already_truncated = variant.variants_truncated;
    variant.sql_text = outcome.sql;
    variant.lookup_disjoint = false;
    variant.sql_source_offsets.clear();
    move_positions(
        &outcome.spliced,
        &mut variant.sql_source_positions,
        variant.line,
    );
    variant.recovered_placeholder_positions = outcome.placeholders;
    variant.variants_truncated |= outcome.poisoned_position.is_some();
    variant.poisoned_member |= outcome.poisoned_position.is_some();
    if let Some(pos) = outcome.poisoned_position.filter(|_| !already_truncated) {
        variant.poisoned_member_position = earliest(variant.poisoned_member_position, pos);
    }
    outcome.poisoned_position.is_some()
}

pub(super) fn apply_arm(objects: &LiteralObjects, arm: &mut QueryArm) {
    apply_call(objects, &mut arm.call);
    apply_starts(objects, &mut arm.starts);
}

pub(super) fn apply_starts(objects: &LiteralObjects, starts: &mut [QueryStart]) {
    for start in starts {
        if let Some(outcome) = rewrite(objects, &start.sql, &[]) {
            start.sql = outcome.sql;
        }
    }
}

pub(super) fn apply_optional(
    objects: &LiteralObjects,
    sql: &mut Option<String>,
    source_positions: &mut Vec<EmbeddedSqlSourcePosition>,
    placeholders: &mut Vec<(u32, u32)>,
    first_line: u32,
) -> Option<(u32, u32)> {
    let outcome = sql
        .as_deref()
        .and_then(|text| rewrite(objects, text, placeholders))?;
    *sql = Some(outcome.sql);
    *placeholders = outcome.placeholders;
    move_positions(&outcome.spliced, source_positions, first_line);
    outcome.poisoned_position
}
fn earliest(current: Option<(u32, u32)>, next: (u32, u32)) -> Option<(u32, u32)> {
    Some(current.map_or(next, |prev| prev.min(next)))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
