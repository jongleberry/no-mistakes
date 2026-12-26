use super::super::super::Collector;
use super::super::member_path::is_transparent_wrapper;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression};
use oxc_ast::AstKind;
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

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

    pub(super) fn is_unknown_runtime_binding(&self, symbol: SymbolId) -> bool {
        let nodes = self.bindings.semantic.nodes();
        let decl_id = self.bindings.semantic.scoping().symbol_declaration(symbol);
        match nodes.kind(decl_id) {
            AstKind::FormalParameter(_)
            | AstKind::FormalParameterRest(_)
            | AstKind::CatchParameter(_) => true,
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
