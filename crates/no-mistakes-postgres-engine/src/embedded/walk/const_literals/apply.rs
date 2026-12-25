use super::LiteralObjects;
use crate::embedded::helpers::split::coordinate;
use crate::embedded::helpers::unpublish::unpublish;
use crate::embedded::placeholders::{
    internal_placeholder, publish_placeholders, publish_placeholders_with_positions,
};
use crate::embedded::source_positions::replace;
use crate::embedded::{
    EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlSourcePosition, EmbeddedSqlVariant, QueryArm,
    QueryStart,
};

struct Outcome {
    sql: String,
    placeholders: Vec<(u32, u32)>,
    poisoned: bool,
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
    let poisoned_self = apply_optional(
        objects,
        &mut call.sql_text,
        &mut call.sql_source_positions,
        &mut call.recovered_placeholder_positions,
        first_line,
    );
    call.poisoned_member |= poisoned_self;
    let mut poisoned = poisoned_self;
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
}

pub(super) fn apply_variant(objects: &LiteralObjects, variant: &mut EmbeddedSqlVariant) -> bool {
    let Some(outcome) = rewrite(
        objects,
        &variant.sql_text,
        &variant.recovered_placeholder_positions,
    ) else {
        return false;
    };
    variant.sql_text = outcome.sql;
    variant.sql_source_offsets.clear();
    move_positions(
        &outcome.spliced,
        &mut variant.sql_source_positions,
        variant.line,
    );
    variant.recovered_placeholder_positions = outcome.placeholders;
    variant.variants_truncated |= outcome.poisoned;
    variant.poisoned_member |= outcome.poisoned;
    outcome.poisoned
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
) -> bool {
    let Some(outcome) = sql
        .as_deref()
        .and_then(|text| rewrite(objects, text, placeholders))
    else {
        return false;
    };
    *sql = Some(outcome.sql);
    *placeholders = outcome.placeholders;
    move_positions(&outcome.spliced, source_positions, first_line);
    outcome.poisoned
}

fn rewrite(objects: &LiteralObjects, text: &str, placeholders: &[(u32, u32)]) -> Option<Outcome> {
    let literals = objects.literals.borrow();
    if literals.is_empty() || !text.contains('\0') {
        return None;
    }
    let unpublished = (!placeholders.is_empty())
        .then(|| unpublish(text, placeholders))
        .flatten();
    let mut out = String::new();
    let mut rest = unpublished.as_deref().unwrap_or(text);
    let mut replaced = false;
    let mut poisoned = false;
    let mut spliced = Vec::new();
    while let Some(start) = rest.find('\0') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let closed = after
            .find('\0')
            .map(|end| (end, &after[..end]))
            .filter(|(_, id)| id.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|(end, id)| id.parse::<usize>().ok().map(|index| (end, index)))
            .and_then(|(end, index)| literals.get(index).map(|splice| (end, splice)));
        if let Some((end, splice)) = closed {
            replaced = true;
            let replacement = if objects.poisoned.contains(&splice.name) {
                poisoned = true;
                internal_placeholder(splice.placeholder as usize)
            } else {
                splice.literal.clone()
            };
            spliced.push(Spliced {
                at: coordinate(&out, out.len()),
                width: end as u32 + 2,
                text: publish_placeholders(replacement.clone()),
            });
            out.push_str(&replacement);
            rest = &after[end + 1..];
            continue;
        }
        // A cooked `'\0'` escape is user SQL, not a splice marker.
        out.push('\0');
        rest = after;
    }
    replaced.then(|| {
        out.push_str(rest);
        let (sql, placeholders) = publish_placeholders_with_positions(out);
        Outcome {
            sql,
            placeholders,
            poisoned,
            spliced,
        }
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
