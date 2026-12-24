//! Positions of a template literal, hole by hole.

use super::{newlines, Positions};
use crate::embedded::{placeholders, tags};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, TemplateLiteral};
use oxc_span::GetSpan;

/// The text that replaced a hole, by the start of the hole's expression.
pub(in crate::embedded) type Expansions = FxHashMap<u32, String>;

/// `expansions` only when they are what `sql` was built from. A hole that
/// stayed a placeholder must keep the width of a placeholder.
pub(super) fn used_by<'e>(
    template: &TemplateLiteral<'_>,
    expansions: &'e Expansions,
    sql: &str,
) -> Option<&'e Expansions> {
    if expansions.is_empty() || template.expressions.is_empty() {
        return None;
    }
    let mut rendered = String::new();
    (render(template, expansions, &mut rendered) && rendered == sql).then_some(expansions)
}

fn render(template: &TemplateLiteral<'_>, expansions: &Expansions, out: &mut String) -> bool {
    template.quasis.iter().enumerate().all(|(index, quasi)| {
        out.push_str(&tags::quasi_text(quasi, false));
        match template.expressions.get(index) {
            None => true,
            Some(hole) => match unwrap_ts_wrappers(hole) {
                Expression::TemplateLiteral(inner) => render(inner, expansions, out),
                _ => expansions
                    .get(&hole.span().start)
                    .map(|text| out.push_str(text))
                    .is_some(),
            },
        }
    })
}

pub(super) fn template_positions(
    template: &TemplateLiteral<'_>,
    source: &str,
    mut line: u32,
    out: &mut Positions,
    raw_mode: bool,
    expansions: Option<&Expansions>,
) {
    let mut end = template.span.start as usize;
    for (index, quasi) in template.quasis.iter().enumerate() {
        let start = quasi.span.start as usize;
        if index > 0 {
            let hole = &template.expressions[index - 1];
            let hole_line = line + newlines(&source[end..hole.span().start as usize]);
            match (expansions, unwrap_ts_wrappers(hole)) {
                (None, _) => out.placeholder(index, hole_line),
                // Written in the hole, so it has lines of its own.
                (Some(_), Expression::TemplateLiteral(inner)) => {
                    let at = hole_line
                        + newlines(&source[hole.span().start as usize..inner.span.start as usize]);
                    template_positions(inner, source, at, out, false, expansions);
                }
                (Some(expansions), _) => {
                    let text = expansions[&hole.span().start].clone();
                    let text = placeholders::publish_placeholders(text);
                    out.inserted = true;
                    out.append_bulk(&text, hole_line, false);
                    out.inserted = false;
                }
            }
        }
        line += newlines(&source[end..start]);
        let raw = &source[start..quasi.span.end as usize];
        let decoded = tags::quasi_text(quasi, raw_mode);
        out.append(
            raw,
            &decoded,
            line,
            raw_mode || quasi.value.cooked.is_none(),
        );
        line += newlines(raw);
        end = quasi.span.end as usize;
    }
}
