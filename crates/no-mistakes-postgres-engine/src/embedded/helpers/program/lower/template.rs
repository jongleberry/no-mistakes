use super::super::Expr;
use super::{expr, Scope};
use crate::embedded::helpers::split::with_origin_entry;
use crate::embedded::tags::{self, is_sql_tag};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::{source_positions, tags::quasi_text};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{TaggedTemplateExpression, TemplateElement, TemplateLiteral};
use oxc_span::GetSpan;

/// The static text of one quasi with exact physical positions.
fn piece(scope: &Scope<'_, '_>, quasi: &TemplateElement<'_>, raw_mode: bool) -> RecoveredSql {
    let source = scope.ctx.source;
    let line = byte_offset_to_line(source, quasi.span.start as usize);
    let raw = &source[quasi.span.start as usize..quasi.span.end as usize];
    let decoded = quasi_text(quasi, raw_mode);
    let broken = quasi.value.cooked.is_none();
    with_origin_entry(RecoveredSql {
        invocations: Default::default(),
        sql: decoded.to_string(),
        line,
        positions: source_positions::piece(raw, &decoded, line, broken || raw_mode),
        origins: source_positions::origins::piece(
            raw,
            &decoded,
            quasi.span.start,
            broken || raw_mode,
        ),
    })
}

pub(super) fn untagged(scope: &mut Scope<'_, '_>, template: &TemplateLiteral<'_>) -> Expr {
    let pieces = template
        .quasis
        .iter()
        .map(|quasi| piece(scope, quasi, false))
        .collect();
    let holes = template
        .expressions
        .iter()
        .map(|hole| (expr::lower(scope, hole), scope.mark(hole.span())))
        .collect();
    Expr::Template(pieces, holes)
}

/// A template under the trusted SQL tag; any other tag stays opaque.
pub(super) fn tagged(scope: &mut Scope<'_, '_>, tagged: &TaggedTemplateExpression<'_>) -> Expr {
    let trusted = is_sql_tag(
        &tagged.tag,
        &mut |name| scope.is_rebound(name),
        scope.ctx.tags,
    );
    if !trusted || tags::is_string_raw_tag_spelling(&tagged.tag) {
        return Expr::Opaque;
    }
    let pieces = tagged
        .quasi
        .quasis
        .iter()
        .map(|quasi| piece(scope, quasi, false))
        .collect();
    let binds_all = scope.ctx.tags.parameterizes_all(&tagged.tag);
    let holes = tagged
        .quasi
        .expressions
        .iter()
        .map(|hole| {
            let value = if binds_all && super::arrays::projected_list(scope, hole) {
                Expr::Num
            } else {
                bind_expression(scope, hole)
            };
            (value, scope.mark(hole.span()))
        })
        .collect();
    if scope.ctx.tags.raw(&tagged.tag) {
        Expr::RawSql(pieces, holes)
    } else {
        Expr::Sql(pieces, holes, binds_all)
    }
}

/// A switch arm must return complete SQL. Keep each module literal's
/// positions, and never fold these operands into arbitrary concatenations.
pub(super) fn returned_text(
    scope: &Scope<'_, '_>,
    expression: &oxc_ast::ast::Expression<'_>,
) -> Option<Expr> {
    use oxc_ast::ast::Expression;
    let Expression::TemplateLiteral(template) = expression else {
        return None;
    };
    if template.expressions.is_empty() {
        return None;
    }
    let mut pieces = template
        .quasis
        .iter()
        .map(|quasi| piece(scope, quasi, false));
    let mut parts = vec![pieces.next()?];
    for (hole, tail) in template.expressions.iter().zip(pieces) {
        let Expression::Identifier(id) = hole else {
            return None;
        };
        parts.push(scope.ctx.tags.module_text(id.span.start)?.clone());
        parts.push(tail);
    }
    crate::embedded::helpers::split::compose(parts).map(Expr::Lit)
}

// A Boolean conversion binds a scalar. Do not fold the receiver or assume
// that the membership check itself returns a particular truth value.
fn bind_expression(scope: &mut Scope<'_, '_>, hole: &oxc_ast::ast::Expression<'_>) -> Expr {
    use oxc_ast::ast::{ChainElement, Expression};
    if let Expression::CallExpression(call) = hole.get_inner_expression() {
        if matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if id.name == "Boolean" && !scope.is_rebound("Boolean"))
            && !call.optional
            && call.arguments.len() == 1
        {
            let receiver = match call.arguments[0]
                .as_expression()
                .map(Expression::get_inner_expression)
            {
                Some(Expression::ChainExpression(chain)) => match &chain.expression {
                    ChainElement::CallExpression(test) => membership_receiver(test, false),
                    _ => None,
                },
                Some(Expression::CallExpression(test)) => membership_receiver(test, false),
                _ => None,
            };
            if receiver.is_some_and(|name| scope.params.iter().any(|param| param == name)) {
                return Expr::Num;
            }
        }
    }
    expr::lower(scope, hole)
}

/// A literal needle and a simple field read cannot pass a local builder as
/// an argument or execute a computed key.
pub(crate) fn membership_receiver<'a>(
    call: &oxc_ast::ast::CallExpression<'a>,
    allow_direct: bool,
) -> Option<&'a str> {
    use oxc_ast::ast::{Argument, Expression};
    let Expression::StaticMemberExpression(method) = call.callee.get_inner_expression() else {
        return None;
    };
    if call.optional
        || method.optional
        || method.property.name != "includes"
        || !matches!(call.arguments.as_slice(), [Argument::StringLiteral(_)])
    {
        return None;
    }
    // The argument walk can also check a direct binding for builder variants.
    // Template lowering only has the parameter names, so keep its field guard.
    if let Expression::Identifier(id) = method.object.get_inner_expression() {
        return allow_direct.then_some(id.name.as_str());
    }
    let Expression::StaticMemberExpression(field) = method.object.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(id) = field.object.get_inner_expression() else {
        return None;
    };
    Some(id.name.as_str())
}
