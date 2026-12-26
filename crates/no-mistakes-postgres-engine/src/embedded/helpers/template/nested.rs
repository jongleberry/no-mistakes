use super::{placeholder_ranges, splice_safe, Spliced, TemplateHelper, MAX_TEMPLATE_SLOTS};
use crate::embedded::helpers::split::{compose, plain, split, Marker};
use crate::embedded::placeholders::internal_placeholder;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression};

pub(super) enum Hole<'a> {
    Param(usize),
    Literal(Spliced<'a>),
    Expanded(RecoveredSql, Vec<usize>),
}

impl TemplateHelper {
    /// Expands this template with arguments from an enclosing template helper.
    pub(super) fn expand(&self, args: &[Hole<'_>]) -> Option<(RecoveredSql, Vec<usize>)> {
        if args.len() != self.parameters {
            return None;
        }
        let markers = placeholder_ranges(&self.sql.sql);
        if markers.len() != self.slots.len() {
            return None;
        }
        let (pieces, origins) = split(&self.sql, &markers);
        let mut parts = Vec::with_capacity(pieces.len() * 2);
        let mut out_slots = Vec::new();
        let mut pieces = pieces.into_iter();
        parts.extend(pieces.next());
        for ((slot, marker), piece) in self.slots.iter().zip(origins).zip(pieces) {
            match &args[*slot] {
                Hole::Param(outer_slot) => {
                    parts.push(plain(internal_placeholder(1), marker));
                    out_slots.push(*outer_slot);
                }
                Hole::Literal(literal) => {
                    let at = literal.at.clone().unwrap_or(marker);
                    parts.push(plain(literal.text.to_string(), at));
                }
                Hole::Expanded(sql, inner_slots) => {
                    parts.push(sql.clone());
                    out_slots.extend_from_slice(inner_slots);
                }
            }
            if out_slots.len() > MAX_TEMPLATE_SLOTS {
                return None;
            }
            parts.push(piece);
        }
        Some((compose(parts)?, out_slots))
    }
}

pub(super) fn assemble_expanded(
    base: &RecoveredSql,
    holes: Vec<Hole<'_>>,
    parameters: usize,
) -> Option<TemplateHelper> {
    let markers = placeholder_ranges(&base.sql);
    if markers.len() != holes.len() {
        return None;
    }
    let (pieces, origins) = split(base, &markers);
    let mut parts = Vec::with_capacity(pieces.len() * 2);
    let mut slots = Vec::new();
    let mut pieces = pieces.into_iter();
    parts.extend(pieces.next());
    for ((hole, marker), piece) in holes.into_iter().zip(origins).zip(pieces) {
        match hole {
            Hole::Param(slot) => {
                parts.push(plain(internal_placeholder(1), marker));
                slots.push(slot);
            }
            Hole::Expanded(expanded, inner_slots) => {
                parts.push(expanded);
                slots.extend(inner_slots);
            }
            Hole::Literal(_) => return None,
        }
        if slots.len() > MAX_TEMPLATE_SLOTS {
            return None;
        }
        parts.push(piece);
    }
    Some(TemplateHelper {
        sql: compose(parts)?,
        slots,
        parameters,
    })
}

pub(super) fn summarize_hole<'a>(
    expression: &'a Expression<'a>,
    names: &[&str],
    source: &str,
    allow_literal: bool,
    resolve_helper: &mut impl FnMut(&str) -> Option<TemplateHelper>,
) -> Option<Hole<'a>> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(ident) => names
            .iter()
            .position(|name| *name == ident.name.as_str())
            .map(Hole::Param),
        Expression::CallExpression(call) => {
            summarize_nested_call(call, names, source, resolve_helper)
        }
        other if allow_literal => literal_hole(other, source).map(Hole::Literal),
        _ => None,
    }
}

fn summarize_nested_call<'a>(
    call: &'a CallExpression<'a>,
    names: &[&str],
    source: &str,
    resolve_helper: &mut impl FnMut(&str) -> Option<TemplateHelper>,
) -> Option<Hole<'a>> {
    if call.optional {
        return None;
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if names.contains(&callee.name.as_str()) {
        return None;
    }
    let helper = resolve_helper(callee.name.as_str())?;
    let args = call
        .arguments
        .iter()
        .map(|arg| summarize_hole(arg.as_expression()?, names, source, true, resolve_helper))
        .collect::<Option<Vec<_>>>()?;
    let (sql, slots) = helper.expand(&args)?;
    Some(Hole::Expanded(sql, slots))
}

fn literal_hole<'a>(expression: &'a Expression<'a>, source: &str) -> Option<Spliced<'a>> {
    let (text, start) = match expression {
        Expression::StringLiteral(literal) => (
            no_mistakes_ts_facts::ast::js_literal(literal),
            literal.span.start,
        ),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            template.quasis.first()?.value.cooked.as_ref()?;
            (
                no_mistakes_ts_facts::ast::template_quasi_text(template.quasis.first()?),
                template.span.start,
            )
        }
        _ => return None,
    };
    splice_safe(&text).then(|| Spliced {
        text,
        at: Some(Marker {
            line: byte_offset_to_line(source, start as usize),
            path: None,
            origin: start + 1,
        }),
    })
}
