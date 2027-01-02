use super::{helpers::binding_names, ServerRouteVisitor};
use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, CatchClause, Class, ClassType, FormalParameters,
    Function, FunctionType, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashSet;

struct BunShadowScope {
    is_function: bool,
    names: HashSet<String>,
}

pub(super) struct BunServeState {
    pub(super) bun_module_names: HashSet<String>,
    pub(super) bun_serve_names: HashSet<String>,
    scopes: Vec<BunShadowScope>,
    in_var_decl: bool,
}

impl Default for BunServeState {
    fn default() -> Self {
        Self {
            bun_module_names: HashSet::new(),
            bun_serve_names: HashSet::new(),
            scopes: vec![BunShadowScope {
                is_function: true,
                names: HashSet::new(),
            }],
            in_var_decl: false,
        }
    }
}

impl BunServeState {
    pub(super) fn is_shadowed(&self, name: &str) -> bool {
        self.scopes.iter().any(|scope| scope.names.contains(name))
    }
    pub(super) fn push_scope(&mut self, is_function: bool) {
        self.scopes.push(BunShadowScope {
            is_function,
            names: HashSet::new(),
        });
    }
    pub(super) fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }
    pub(super) fn note_lexical_binding(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.names.insert(name.to_string());
        }
    }

    fn note_var_binding(&mut self, name: &str) {
        if let Some(scope) = self.scopes.iter_mut().rev().find(|scope| scope.is_function) {
            scope.names.insert(name.to_string());
        }
    }
    pub(super) fn note_binding(&mut self, name: &str) {
        if self.in_var_decl {
            self.note_var_binding(name);
        } else {
            self.note_lexical_binding(name);
        }
    }
    pub(super) fn note_pattern_excluding(
        &mut self,
        pattern: &BindingPattern<'_>,
        excluded: &HashSet<String>,
    ) {
        for name in binding_names(pattern) {
            if !excluded.contains(&name) {
                self.note_binding(&name);
            }
        }
    }

    fn note_lexical_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in binding_names(pattern) {
            self.note_lexical_binding(&name);
        }
    }

    fn note_params(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            self.note_lexical_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.note_lexical_pattern(&rest.rest.argument);
        }
    }
}

impl<'a> ServerRouteVisitor<'a> {
    pub(super) fn visit_bun_block<F: FnOnce(&mut Self)>(&mut self, walk_fn: F) {
        self.bun.push_scope(false);
        self.const_strings.push_scope();
        walk_fn(self);
        self.const_strings.pop_scope();
        self.bun.pop_scope();
    }
    pub(super) fn visit_bun_var_decl(&mut self, decl: &VariableDeclaration<'a>) {
        let prev = self.bun.in_var_decl;
        self.bun.in_var_decl = matches!(decl.kind, VariableDeclarationKind::Var);
        if decl.kind == VariableDeclarationKind::Const {
            // Each initializer can use the bindings of earlier declarators.
            for binding in &decl.declarations {
                self.visit_variable_declarator(binding);
                self.record_awaited_imports(binding);
                self.const_strings.note_list(binding);
            }
        } else {
            walk::walk_variable_declaration(self, decl);
            if self.bun.in_var_decl {
                let owner = self.bun.scopes.iter().rposition(|scope| scope.is_function);
                self.const_strings.finish_var(decl, owner);
            }
        }
        self.bun.in_var_decl = prev;
    }
    pub(super) fn visit_bun_function(
        &mut self,
        func: &Function<'a>,
        flags: oxc_semantic::ScopeFlags,
    ) {
        let is_decl = matches!(func.r#type, FunctionType::FunctionDeclaration);
        if is_decl {
            self.index_nested(&func.params);
            if let Some(id) = &func.id {
                self.bun.note_lexical_binding(id.name.as_str());
                self.const_strings.bind_function(id.name.as_str(), func);
            }
        }
        self.bun.push_scope(true);
        self.const_strings.push_scope();
        if !is_decl {
            if let Some(id) = &func.id {
                self.bun.note_lexical_binding(id.name.as_str());
                self.const_strings.bind_function(id.name.as_str(), func);
            }
        }
        self.bun.note_params(&func.params);
        self.const_strings.clear_params(
            &func.params,
            self.plugin_params.get(&func.params.span.start),
        );
        walk::walk_function(self, func, flags);
        self.const_strings.pop_scope();
        self.bun.pop_scope();
    }
    pub(super) fn visit_bun_arrow(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.bun.push_scope(true);
        self.const_strings.push_scope();
        self.bun.note_params(&arrow.params);
        self.const_strings.clear_params(
            &arrow.params,
            self.plugin_params.get(&arrow.params.span.start),
        );
        walk::walk_arrow_function_expression(self, arrow);
        self.const_strings.pop_scope();
        self.bun.pop_scope();
    }
    pub(super) fn visit_bun_catch(&mut self, clause: &CatchClause<'a>) {
        self.bun.push_scope(false);
        self.const_strings.push_scope();
        if let Some(param) = &clause.param {
            self.bun.note_lexical_pattern(&param.pattern);
            self.const_strings.clear_pattern(&param.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.const_strings.pop_scope();
        self.bun.pop_scope();
    }
    pub(super) fn visit_bun_class(&mut self, class: &Class<'a>) {
        if matches!(class.r#type, ClassType::ClassDeclaration) {
            if let Some(id) = &class.id {
                self.bun.note_lexical_binding(id.name.as_str());
                self.const_strings.clear_binding(id.name.as_str());
            }
            walk::walk_class(self, class);
        } else {
            self.visit_bun_block(|this| {
                if let Some(id) = &class.id {
                    this.bun.note_lexical_binding(id.name.as_str());
                    this.const_strings.clear_binding(id.name.as_str());
                }
                walk::walk_class(this, class);
            });
        }
    }
}
