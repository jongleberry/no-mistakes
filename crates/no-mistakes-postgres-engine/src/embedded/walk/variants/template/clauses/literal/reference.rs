//! A clause read through a named constant, reported where it is named.

use super::{is_union, keep, Recovered, ScopeVisitor};
use crate::embedded::{source_positions, EmbeddedSqlKind};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use oxc_syntax::number::ToJsString;

pub(super) fn constant(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    let Expression::Identifier(ident) = expr else {
        return None;
    };
    let name = ident.name.as_str();
    let binding = visitor.lookup(name)?;
    if binding.builder_identity.is_some() {
        return None;
    }
    // Only template interpolation converts a numeric constant to SQL text.
    // Keep its numeric kind so addition and truthiness retain JS semantics.
    if let Some(number) = binding
        .value_identity
        .and_then(|id| visitor.literal_objects.numbers.get(&id))
    {
        let mut value = Recovered::empty(binding.line);
        value.sql = number.to_js_string();
        value.value = super::ValueKind::Number(*number != 0.0);
        return Some(at_reference(visitor, expr, vec![value]));
    }
    let variants = binding.variants?;
    let values = if binding.kind == EmbeddedSqlKind::ImmutableLocal {
        let sql = binding.sql?;
        (variants.len() == 1 && variants[0].sql == sql)
            .then(|| keep(variants, constraints))
            .flatten()?
    } else {
        is_union(visitor, name)
            .then(|| keep(variants, constraints))
            .flatten()?
    };
    // One shared declaration must not collapse every caller into one finding.
    Some(at_reference(visitor, expr, values))
}

pub(super) fn at_reference(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    mut values: Vec<Recovered>,
) -> Vec<Recovered> {
    let start = expr.span().start;
    let line = byte_offset_to_line(visitor.source, start as usize);
    let positions = source_positions::for_expression(expr, visitor.source, start as usize, line);
    for value in &mut values {
        value.line = line;
        value.origins = vec![start; value.sql.len()];
        value.positions = positions.clone();
        source_positions::pin_unmapped(&mut value.positions, &value.sql, line);
    }
    values
}
