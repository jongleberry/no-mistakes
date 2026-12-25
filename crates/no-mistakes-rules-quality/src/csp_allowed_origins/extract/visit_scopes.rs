use super::csp_strings::is_csp_identifier;
use super::OriginVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, CatchClause, ConditionalExpression, Expression, ForInStatement, ForOfStatement,
    ForStatement, ForStatementInit, ForStatementLeft, Function, SwitchStatement,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

impl OriginVisitor<'_> {
    pub(super) fn visit_scoped_function(&mut self, func: &Function<'_>, flags: ScopeFlags) {
        let name = func.id.as_ref().map(|id| id.name.as_str());
        let is_csp = self.csp_depth == 0 && name.is_some_and(is_csp_identifier);
        let prev = std::mem::replace(&mut self.in_csp_fn, is_csp);
        let (s0, u0) = self.counts();
        let stmts = func
            .body
            .as_ref()
            .map_or(&[][..], |b| b.statements.as_slice());
        self.push_statement_scope(stmts, true);
        self.scopes.define_unknown_params(&func.params);
        walk::walk_function(self, func, flags);
        self.scopes.pop_scope();
        self.in_csp_fn = prev;
        if let Some(name) = name.filter(|_| is_csp) {
            self.note_resolved_binding(name, s0, u0);
        }
    }

    pub(super) fn visit_scoped_catch(&mut self, clause: &CatchClause<'_>) {
        self.scopes.push_scope();
        if let Some(param) = &clause.param {
            self.scopes.define_unknown_pattern(&param.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.scopes.pop_scope();
    }

    pub(super) fn visit_scoped_for(&mut self, stmt: &ForStatement<'_>) {
        self.scopes.push_scope();
        if let Some(ForStatementInit::VariableDeclaration(decl)) = &stmt.init {
            for d in &decl.declarations {
                self.scopes.define_unknown_pattern(&d.id);
            }
        }
        walk::walk_for_statement(self, stmt);
        self.scopes.pop_scope();
    }

    pub(super) fn visit_scoped_for_in(&mut self, stmt: &ForInStatement<'_>) {
        self.scopes.push_scope();
        if let ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for d in &decl.declarations {
                self.scopes.define_unknown_pattern(&d.id);
            }
        }
        walk::walk_for_in_statement(self, stmt);
        self.scopes.pop_scope();
    }

    pub(super) fn visit_scoped_for_of(&mut self, stmt: &ForOfStatement<'_>) {
        self.scopes.push_scope();
        if let ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for d in &decl.declarations {
                self.scopes.define_unknown_pattern(&d.id);
            }
        }
        walk::walk_for_of_statement(self, stmt);
        self.scopes.pop_scope();
    }

    pub(super) fn visit_scoped_switch(&mut self, stmt: &SwitchStatement<'_>) {
        self.scopes.push_scope();
        let mut names = Vec::new();
        for case in &stmt.cases {
            super::scopes::collect_direct_lexical_names(&case.consequent, &mut names);
        }
        self.scopes.predeclare_names(names);
        walk::walk_switch_statement(self, stmt);
        self.scopes.pop_scope();
    }

    pub(super) fn visit_scoped_conditional(&mut self, expr: &ConditionalExpression<'_>) {
        self.visit_expression(&expr.test);
        self.visit_csp_expr(
            |_| super::csp_strings::try_collect_conditional(expr),
            |this| {
                this.visit_expression(&expr.consequent);
                this.visit_expression(&expr.alternate);
            },
        );
    }

    pub(super) fn visit_declarator_with_kind(
        &mut self,
        decl: &VariableDeclarator<'_>,
        is_const: bool,
    ) {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            walk::walk_variable_declarator(self, decl);
            return;
        };
        let Some(init) = &decl.init else {
            return;
        };
        let name = id.name.as_str();
        if is_const && !self.scopes.is_module_scope() {
            self.scopes.define_const(name, init);
        }
        let is_csp_name = is_csp_identifier(name);
        if is_const {
            if let Expression::ConditionalExpression(cond) = unwrap_ts_wrappers(init) {
                if self.try_collect_const_conditional(decl, init, is_csp_name) {
                    self.visit_expression(&cond.test);
                    self.csp_depth += 1;
                    self.visit_expression(&cond.consequent);
                    self.visit_expression(&cond.alternate);
                    self.csp_depth -= 1;
                    if is_csp_name {
                        self.resolved_bindings.insert(name.to_owned());
                    }
                    return;
                }
            }
        }
        if self.csp_depth != 0 || !is_csp_name {
            walk::walk_variable_declarator(self, decl);
            return;
        }
        let (s0, u0) = self.counts();
        match unwrap_ts_wrappers(init) {
            Expression::ArrowFunctionExpression(arrow) => self.walk_csp_arrow(arrow),
            Expression::FunctionExpression(func) => {
                let prev = std::mem::replace(&mut self.in_csp_fn, true);
                let stmts = func
                    .body
                    .as_ref()
                    .map_or(&[][..], |b| b.statements.as_slice());
                self.push_statement_scope(stmts, true);
                self.scopes.define_unknown_params(&func.params);
                walk::walk_function(self, func, ScopeFlags::Function);
                self.scopes.pop_scope();
                self.in_csp_fn = prev;
            }
            _ => self.walk_csp_value_expr(init),
        }
        self.note_resolved_binding(name, s0, u0);
    }
}
