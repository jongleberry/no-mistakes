use super::hoisted;
use crate::ast;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrowFunctionBody, Expression, ObjectExpression, ObjectPropertyKind};
use oxc_semantic::{Semantic, SymbolId};
use oxc_span::{GetSpan, Span};

mod calls;
mod jsx;
mod stmts;

pub(super) fn is_isolated_factory(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
    cache: &mut hoisted::HoistedCache,
) -> bool {
    let expr = unwrap_ts_wrappers(expr);
    let mut ctx = Ctx {
        semantic,
        cache,
        local_span: expr.span(),
        allow_writes_in_fn: false,
    };
    match expr {
        Expression::ArrowFunctionExpression(f) => {
            if !f.params.items.is_empty() || f.params.rest.is_some() {
                return false;
            }
            match &f.body {
                ArrowFunctionBody::FunctionBody(body) => ctx.factory_body(body),
                _ => f.body.as_expression().is_some_and(|e| ctx.expr(e)),
            }
        }
        Expression::FunctionExpression(f) if !f.generator => {
            if !f.params.items.is_empty() || f.params.rest.is_some() {
                return false;
            }
            f.body.as_deref().is_some_and(|body| ctx.factory_body(body))
        }
        _ => false,
    }
}

pub(super) fn is_isolated_expr(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
    cache: &mut hoisted::HoistedCache,
) -> bool {
    let mut ctx = Ctx {
        semantic,
        cache,
        local_span: expr.span(),
        allow_writes_in_fn: false,
    };
    ctx.expr(expr)
}

pub(super) struct Ctx<'s, 'b, 'c> {
    pub(super) semantic: &'s Semantic<'b>,
    pub(super) cache: &'c mut hoisted::HoistedCache,
    pub(super) local_span: Span,
    pub(super) allow_writes_in_fn: bool,
}

impl Ctx<'_, '_, '_> {
    pub(super) fn expr(&mut self, raw: &Expression<'_>) -> bool {
        let expr = unwrap_ts_wrappers(raw);
        match expr {
            Expression::StringLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::RegExpLiteral(_) => true,
            Expression::ObjectExpression(o) => self.object(o),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                self.fn_expr(expr)
            }
            Expression::Identifier(id) => self.identifier(id),
            Expression::JSXElement(el) => self.jsx_element(el),
            Expression::JSXFragment(fr) => fr.children.iter().all(|c| self.jsx_child(c)),
            Expression::CallExpression(call) => self.call(call),
            Expression::NewExpression(new) => self.new_expr(new),
            _ => self.compound_expr(expr),
        }
    }

    fn compound_expr(&mut self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::TemplateLiteral(t) => t.expressions.iter().all(|e| self.expr(e)),
            Expression::UnaryExpression(u) => self.expr(&u.argument),
            Expression::BinaryExpression(b) => self.expr(&b.left) && self.expr(&b.right),
            Expression::LogicalExpression(l) => self.expr(&l.left) && self.expr(&l.right),
            Expression::ConditionalExpression(c) => {
                self.expr(&c.test) && self.expr(&c.consequent) && self.expr(&c.alternate)
            }
            Expression::SequenceExpression(s) => s.expressions.iter().all(|e| self.expr(e)),
            Expression::ArrayExpression(a) => a
                .elements
                .iter()
                .all(|e| e.as_expression().is_some_and(|e| self.expr(e))),
            Expression::StaticMemberExpression(m) => {
                !m.optional && self.expr(&m.object) && m.property.name != "__proto__"
            }
            _ => false,
        }
    }

    fn fn_expr(&mut self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::ArrowFunctionExpression(f) => {
                f.params
                    .items
                    .iter()
                    .all(|p| self.pattern_isolated(&p.pattern))
                    && f.params
                        .rest
                        .as_ref()
                        .is_none_or(|r| self.pattern_isolated(&r.rest.argument))
                    && match &f.body {
                        ArrowFunctionBody::FunctionBody(b) => self.nested_fn_body(b),
                        _ => f.body.as_expression().is_some_and(|e| {
                            let prev = self.allow_writes_in_fn;
                            self.allow_writes_in_fn = true;
                            let ok = self.expr(e);
                            self.allow_writes_in_fn = prev;
                            ok
                        }),
                    }
            }
            Expression::FunctionExpression(f) if !f.generator => {
                f.params
                    .items
                    .iter()
                    .all(|p| self.pattern_isolated(&p.pattern))
                    && f.params
                        .rest
                        .as_ref()
                        .is_none_or(|r| self.pattern_isolated(&r.rest.argument))
                    && f.body.as_deref().is_none_or(|b| self.nested_fn_body(b))
            }
            _ => false,
        }
    }

    fn object(&mut self, obj: &ObjectExpression<'_>) -> bool {
        obj.properties.iter().all(|p| match p {
            ObjectPropertyKind::ObjectProperty(prop) => {
                !prop.key.is_computed()
                    && ast::property_key_name(&prop.key).is_some_and(|k| k != "__proto__")
                    && self.expr(&prop.value)
            }
            ObjectPropertyKind::SpreadProperty(spread) => self.expr(&spread.argument),
            ObjectPropertyKind::MethodProperty(_) => false,
        })
    }

    pub(super) fn identifier(&mut self, id: &oxc_ast::ast::IdentifierReference<'_>) -> bool {
        let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
        else {
            return matches!(id.name.as_str(), "undefined" | "NaN" | "Infinity");
        };
        if is_symbol_in_span(symbol, self.semantic, self.local_span) {
            return true;
        }
        hoisted::is_proven_const(symbol, self.semantic, self.cache)
    }
}

pub(super) fn is_symbol_in_span(symbol: SymbolId, semantic: &Semantic<'_>, span: Span) -> bool {
    let decl_span = semantic
        .nodes()
        .kind(semantic.scoping().symbol_declaration(symbol))
        .span();
    span.start <= decl_span.start && decl_span.end <= span.end
}
