use super::super::super::Collector;
use super::super::member_path::is_transparent_wrapper;
use super::key::MAX_CONDITION_DEPTH;
use super::relation::LiteralKey;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;
use oxc_syntax::operator::UnaryOperator;

mod params;

fn is_non_env_expr(expr: &Expression<'_>) -> bool {
    matches!(
        expr,
        Expression::BigIntLiteral(_)
            | Expression::FunctionExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::ClassExpression(_)
            | Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::RegExpLiteral(_)
    ) || matches!(
        expr,
        Expression::UnaryExpression(u)
            if matches!(
                u.operator,
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus | UnaryOperator::BitwiseNot
            )
    )
}

fn is_non_empty_string_array(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expr),
        Expression::ArrayExpression(arr)
            if !arr.elements.is_empty()
                && arr.elements.iter().all(|el| {
                    matches!(
                        el.as_expression().map(unwrap_ts_wrappers),
                        Some(Expression::StringLiteral(_))
                    )
                })
    )
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn is_uninitialized_local_var(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(decl) = nodes.kind(decl_id) else {
            return false;
        };
        if decl.init.is_some() {
            return false;
        }
        let parent_id = nodes.parent_id(decl_id);
        let AstKind::VariableDeclaration(var_decl) = nodes.kind(parent_id) else {
            return false;
        };
        !var_decl.declare
            && !matches!(
                nodes.parent_kind(parent_id),
                AstKind::ForInStatement(_) | AstKind::ForOfStatement(_) | AstKind::TSModuleBlock(_)
            )
    }

    pub(super) fn is_always_truthy_decl(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        match nodes.kind(decl_id) {
            AstKind::Function(func) => !func.declare,
            AstKind::Class(class) => !class.declare,
            _ => false,
        }
    }

    pub(super) fn is_known_non_env_value(
        &self,
        expression: &'ast Expression<'ast>,
        depth: usize,
    ) -> bool {
        if depth > MAX_CONDITION_DEPTH {
            return false;
        }
        let expr = unwrap_ts_wrappers(expression);
        if self
            .const_literal(expr, depth)
            .is_some_and(|lit| !matches!(lit, LiteralKey::String(_) | LiteralKey::Undefined))
        {
            return true;
        }
        if is_non_env_expr(expr) || self.is_bare_env_object(expr, depth) {
            return true;
        }
        let Expression::Identifier(id) = expr else {
            return false;
        };
        let Some(sym) = self.bindings.symbol(id) else {
            return matches!(id.name.as_str(), "NaN" | "Infinity");
        };
        (self.is_immutable_symbol(sym) && self.is_always_truthy_decl(sym))
            || self
                .immutable_const_init(id)
                .is_some_and(|init| self.is_known_non_env_value(init, depth + 1))
    }

    pub(super) fn is_unknown_runtime_binding(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        match nodes.kind(decl_id) {
            AstKind::FormalParameter(_) => self.is_external_callback_param(decl_id),
            AstKind::VariableDeclarator(decl) if decl.init.is_none() => {
                let parent_id = nodes.parent_id(decl_id);
                let AstKind::VariableDeclaration(var_decl) = nodes.kind(parent_id) else {
                    return false;
                };
                var_decl.declare
                    || matches!(nodes.parent_kind(parent_id), AstKind::TSModuleBlock(_))
            }
            _ => false,
        }
    }

    pub(super) fn is_string_literal_iter_binding(&self, expr: &'ast Expression<'ast>) -> bool {
        let Expression::Identifier(ident) = unwrap_ts_wrappers(expr) else {
            return false;
        };
        let Some(symbol) = self.bindings.symbol(ident) else {
            return false;
        };
        if !self.is_immutable_symbol(symbol) {
            return false;
        }
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(decl) = nodes.kind(decl_id) else {
            return false;
        };
        if decl.init.is_some() || !matches!(decl.id, BindingPattern::BindingIdentifier(_)) {
            return false;
        }
        let parent_id = nodes.parent_id(decl_id);
        let AstKind::VariableDeclaration(_) = nodes.kind(parent_id) else {
            return false;
        };
        let AstKind::ForOfStatement(for_of) = nodes.parent_kind(parent_id) else {
            return false;
        };
        match unwrap_ts_wrappers(&for_of.right) {
            Expression::Identifier(arr_id) => {
                let Some(arr_sym) = self.bindings.symbol(arr_id) else {
                    return false;
                };
                self.read_constants
                    .cached_unmutated_string_array(arr_sym, || {
                        if !self
                            .bindings
                            .constant_initializer(arr_id)
                            .is_some_and(is_non_empty_string_array)
                        {
                            return false;
                        }
                        let scope = self.bindings.semantic.scoping();
                        scope.get_resolved_references(arr_sym).all(|r| {
                            if r.is_write() {
                                return false;
                            }
                            let mut span = nodes.kind(r.node_id()).span();
                            for parent in nodes.ancestor_kinds(r.node_id()) {
                                if is_transparent_wrapper(parent) {
                                    span = parent.span();
                                    continue;
                                }
                                return matches!(
                                    parent,
                                    AstKind::ForOfStatement(s) if s.right.span() == span
                                );
                            }
                            false
                        })
                    })
            }
            other => is_non_empty_string_array(other),
        }
    }
}
