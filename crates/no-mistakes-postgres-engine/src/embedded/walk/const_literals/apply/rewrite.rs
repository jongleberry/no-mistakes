//! Rewrite `const_literals` splice markers and record the first poisoned placeholder.
use super::super::LiteralObjects;
use super::{Outcome, Spliced};
use crate::embedded::helpers::split::coordinate;
use crate::embedded::helpers::unpublish::unpublish;
use crate::embedded::placeholders::{
    internal_placeholder, markers, publish_placeholders, publish_placeholders_with_positions,
};

pub(super) fn rewrite(
    objects: &LiteralObjects,
    text: &str,
    placeholders: &[(u32, u32)],
) -> Option<Outcome> {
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
    let mut first_poisoned: Option<usize> = None;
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
                first_poisoned.get_or_insert_with(|| markers(&out).count());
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
        let poisoned_position = first_poisoned.and_then(|index| placeholders.get(index).copied());
        Outcome {
            sql,
            placeholders,
            poisoned_position,
            spliced,
        }
    })
}
