use super::super::{bindings, hoisted};
use super::{is_symbol_in_span, Ctx};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference, NewExpression};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use oxc_span::Span;

const MOCK_CHAIN_METHODS: &[&str] = &[
    "mockReturnValue",
    "mockReturnValueOnce",
    "mockResolvedValue",
    "mockResolvedValueOnce",
    "mockRejectedValue",
    "mockRejectedValueOnce",
    "mockImplementation",
    "mockImplementationOnce",
    "mockReturnThis",
    "mockName",
    "mockClear",
    "mockReset",
];

impl Ctx<'_, '_, '_> {
    pub(super) fn call(&mut self, call: &CallExpression<'_>) -> bool {
        if call.optional
            || !call
                .arguments
                .iter()
                .all(|a| a.as_expression().is_some_and(|e| self.expr(e)))
        {
            return false;
        }
        if is_vi_fn_or_chain(call, self, false) || is_promise_factory(call, self.semantic) {
            return true;
        }
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id) => {
                if self.allow_writes_in_fn && is_local_symbol(id, self.semantic, self.local_span) {
                    return true;
                }
                self.is_proven_local_fn(id)
            }
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                self.expr(&call.callee)
            }
            _ => false,
        }
    }

    pub(super) fn new_expr(&mut self, new: &NewExpression<'_>) -> bool {
        let Expression::Identifier(id) = unwrap_ts_wrappers(&new.callee) else {
            return false;
        };
        if !matches!(id.name.as_str(), "Error" | "TypeError" | "RangeError") {
            return false;
        }
        let is_unbound = id
            .reference_id
            .get()
            .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
            .is_none();
        is_unbound
            && new
                .arguments
                .iter()
                .all(|a| a.as_expression().is_some_and(|e| self.expr(e)))
    }

    fn is_proven_local_fn(&mut self, id: &IdentifierReference<'_>) -> bool {
        let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
        else {
            return false;
        };
        let decl = self.semantic.scoping().symbol_declaration(symbol);
        if is_symbol_in_span(symbol, self.semantic, self.local_span) {
            return matches!(self.semantic.nodes().kind(decl), AstKind::Function(_))
                || matches!(
                    self.semantic.nodes().kind(decl),
                    AstKind::VariableDeclarator(d)
                        if !self
                            .semantic
                            .scoping()
                            .get_resolved_references(symbol)
                            .any(|r| r.is_write())
                            && matches!(
                                d.init.as_ref().map(unwrap_ts_wrappers),
                                Some(
                                    Expression::ArrowFunctionExpression(_)
                                        | Expression::FunctionExpression(_)
                                )
                            )
                );
        }
        hoisted::is_proven_const(symbol, self.semantic, self.cache)
    }
}

fn is_local_symbol(id: &IdentifierReference<'_>, semantic: &Semantic<'_>, span: Span) -> bool {
    id.reference_id
        .get()
        .and_then(|r| semantic.scoping().get_reference(r).symbol_id())
        .is_some_and(|sym| is_symbol_in_span(sym, semantic, span))
}

fn is_vi_fn_or_chain(
    call: &CallExpression<'_>,
    ctx: &mut Ctx<'_, '_, '_>,
    check_args: bool,
) -> bool {
    if check_args
        && !call
            .arguments
            .iter()
            .all(|a| a.as_expression().is_some_and(|e| ctx.expr(e)))
    {
        return false;
    }
    let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() else {
        return false;
    };
    if member.optional() {
        return false;
    }
    let Some(prop) = member.static_property_name().and_then(|p| p.as_str()) else {
        return false;
    };
    if prop == "fn" {
        return matches!(
            unwrap_ts_wrappers(member.object()),
            Expression::Identifier(id) if bindings::is_vitest_binding(id, ctx.semantic)
        );
    }
    MOCK_CHAIN_METHODS.contains(&prop)
        && matches!(
            unwrap_ts_wrappers(member.object()),
            Expression::CallExpression(inner)
                if !inner.optional && is_vi_fn_or_chain(inner, ctx, true)
        )
}

fn is_promise_factory(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    let Some(member) = unwrap_ts_wrappers(&call.callee).as_member_expression() else {
        return false;
    };
    if member.optional()
        || !matches!(
            member.static_property_name().and_then(|p| p.as_str()),
            Some("resolve" | "reject")
        )
    {
        return false;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(member.object()) else {
        return false;
    };
    id.name == "Promise"
        && id
            .reference_id
            .get()
            .and_then(|r| semantic.scoping().get_reference(r).symbol_id())
            .is_none()
}
