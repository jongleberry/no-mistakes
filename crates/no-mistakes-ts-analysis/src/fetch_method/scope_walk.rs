use super::env::{empty_set, ConstDecl, ConstId};
use super::scope_decls::{
    collect_block_lexicals, collect_hoisted_vars, register_pattern_opaque, Binding, Scope,
};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use no_mistakes_ts_facts::ast::member_property_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, CallExpression, Expression, ForStatementLeft, FormalParameters, FunctionBody,
    IdentifierReference, NewExpression, ObjectExpression, ObjectPropertyKind, Program,
    VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};

pub(super) struct WalkedScopes {
    pub(super) bound_spans: FxHashSet<u32>,
    pub(super) const_refs: FxHashMap<u32, ConstId>,
    pub(super) const_decls: Vec<ConstDecl>,
}

pub(super) struct ScopeWalker<'a> {
    pub(super) scopes: Vec<Scope<'a>>,
    pub(super) bound_spans: FxHashSet<u32>,
    pub(super) const_refs: FxHashMap<u32, ConstId>,
    pub(super) const_decls: Vec<ConstDecl>,
    pub(super) safe_read_spans: FxHashSet<u32>,
}

impl<'a> ScopeWalker<'a> {
    pub(super) fn collect(program: &Program<'a>) -> WalkedScopes {
        let mut root = Scope::new();
        let mut const_decls = Vec::new();
        collect_hoisted_vars(&program.body, &mut root);
        collect_block_lexicals(&program.body, &mut root, &mut const_decls);
        let mut walker = Self {
            scopes: vec![root],
            bound_spans: empty_set(),
            const_refs: fx_map(),
            const_decls,
            safe_read_spans: empty_set(),
        };
        for stmt in &program.body {
            walker.visit_statement(stmt);
        }
        for (&span, &id) in &walker.const_refs {
            if walker.safe_read_spans.contains(&span) {
                walker.const_decls[id.0 as usize].safe_ref_count += 1;
            }
        }
        WalkedScopes {
            bound_spans: walker.bound_spans,
            const_refs: walker.const_refs,
            const_decls: walker.const_decls,
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Option<Binding> {
        self.scopes
            .iter()
            .rev()
            .find_map(|s| s.bindings.get(name).copied())
    }

    pub(super) fn register_params(&mut self, params: &FormalParameters<'a>) {
        if let Some(scope) = self.scopes.last_mut() {
            for item in &params.items {
                register_pattern_opaque(&item.pattern, scope);
            }
            if let Some(rest) = &params.rest {
                register_pattern_opaque(&rest.rest.argument, scope);
            }
        }
    }

    pub(super) fn walk_function_body(&mut self, body: &FunctionBody<'a>) {
        let mut scope = Scope::new();
        collect_hoisted_vars(&body.statements, &mut scope);
        collect_block_lexicals(&body.statements, &mut scope, &mut self.const_decls);
        self.scopes.push(scope);
        for stmt in &body.statements {
            self.visit_statement(stmt);
        }
        self.scopes.pop();
    }

    pub(super) fn walk_for_left_loop(
        &mut self,
        left: &ForStatementLeft<'a>,
        body: impl FnOnce(&mut Self),
    ) {
        let mut scope = Scope::new();
        if let ForStatementLeft::VariableDeclaration(v) = left {
            if v.kind != VariableDeclarationKind::Var {
                for d in &v.declarations {
                    register_pattern_opaque(&d.id, &mut scope);
                }
            }
        }
        self.scopes.push(scope);
        body(self);
        self.scopes.pop();
    }

    pub(super) fn mark_safe_arg(&mut self, arg: Option<&Argument<'a>>) {
        if let Some(expr) = arg.and_then(Argument::as_expression) {
            self.mark_safe_expr(expr);
        }
    }

    pub(super) fn mark_safe_expr(&mut self, expr: &Expression<'a>) {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => {
                self.safe_read_spans.insert(id.span.start);
            }
            Expression::ConditionalExpression(c) => {
                self.mark_safe_expr(&c.consequent);
                self.mark_safe_expr(&c.alternate);
            }
            Expression::LogicalExpression(l) => {
                self.mark_safe_expr(&l.left);
                self.mark_safe_expr(&l.right);
            }
            Expression::SequenceExpression(s) => {
                if let Some(last) = s.expressions.last() {
                    self.mark_safe_expr(last);
                }
            }
            _ => {}
        }
    }

    pub(super) fn record_ident_ref(&mut self, ident: &IdentifierReference<'a>) {
        if let Some(binding) = self.lookup(ident.name.as_str()) {
            self.bound_spans.insert(ident.span.start);
            if let Binding::Const(id) = binding {
                self.const_refs.insert(ident.span.start, id);
                self.const_decls[id.0 as usize].ref_count += 1;
            }
        }
    }

    pub(super) fn record_object(&mut self, obj: &ObjectExpression<'a>) {
        for prop in &obj.properties {
            if let ObjectPropertyKind::SpreadProperty(spread) = prop {
                self.mark_safe_expr(&spread.argument);
            }
        }
        walk::walk_object_expression(self, obj);
    }

    fn is_global_callee(&self, expr: &Expression<'a>, name: &str) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => id.name == name && self.lookup(name).is_none(),
            other => other.as_member_expression().is_some_and(|m| {
                member_property_name(m).as_deref() == Some(name)
                    && matches!(unwrap_ts_wrappers(m.object()), Expression::Identifier(root)
                        if matches!(root.name.as_str(), "globalThis" | "window" | "self" | "global")
                            && self.lookup(root.name.as_str()).is_none())
            }),
        }
    }

    pub(super) fn record_call(&mut self, call: &CallExpression<'a>) {
        if self.is_global_callee(&call.callee, "fetch") {
            self.mark_safe_arg(call.arguments.first());
            self.mark_safe_arg(call.arguments.get(1));
        }
        walk::walk_call_expression(self, call);
    }

    pub(super) fn record_new(&mut self, new_expr: &NewExpression<'a>) {
        if self.is_global_callee(&new_expr.callee, "Request") {
            self.mark_safe_arg(new_expr.arguments.first());
            self.mark_safe_arg(new_expr.arguments.get(1));
        }
        walk::walk_new_expression(self, new_expr);
    }
}
