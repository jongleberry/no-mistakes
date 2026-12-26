use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_calls::walk_call;
use oxc_ast::ast::{
    ArrowFunctionExpression, BlockStatement, CallExpression, CatchClause, Expression,
    ForInStatement, ForOfStatement, ForStatement, Function, StaticBlock, SwitchCase, TSType,
    TaggedTemplateExpression, UnaryOperator, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;

impl<'a> Visit<'a> for BodyWalker<'a, '_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}

    fn visit_expression(&mut self, expr: &Expression<'a>) {
        match expr {
            Expression::AssignmentExpression(a)
                if self
                    .ctx
                    .identity_stores
                    .contains(&(a.span.start, a.span.end)) =>
            {
                self.visit_quiet(&a.right);
            }
            Expression::UnaryExpression(u)
                if matches!(
                    u.operator,
                    UnaryOperator::LogicalNot | UnaryOperator::Typeof
                ) =>
            {
                self.visit_quiet(&u.argument);
            }
            Expression::BinaryExpression(b) if super::identity::comparison(b) => {
                self.visit_quiet(&b.left);
                self.visit_quiet(&b.right);
            }
            Expression::ConditionalExpression(c) => {
                self.visit_quiet(&c.test);
                self.visit_expression(&c.consequent);
                self.visit_expression(&c.alternate);
            }
            Expression::LogicalExpression(l)
                if l.operator == oxc_ast::ast::LogicalOperator::And =>
            {
                self.visit_quiet(&l.left);
                self.visit_expression(&l.right);
            }
            Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ChainExpression(_) => {
                if let Some(binding) = resolve_tracked_expr(self, expr) {
                    self.mark_unresolved(binding, expr.span());
                } else if !self.record_member_read(expr) {
                    walk::walk_expression(self, expr);
                }
            }
            _ => walk::walk_expression(self, expr),
        }
    }

    fn visit_return_statement(&mut self, stmt: &oxc_ast::ast::ReturnStatement<'a>) {
        if let Some(expr) = &stmt.argument {
            self.record_returned(expr);
            if !self.ctx.opened.is_empty() {
                if let Some(built) = super::library_built::built(self, expr).cloned() {
                    self.mark_built_unresolved(&built, expr.span());
                }
            }
            self.visit_quiet(expr);
        }
    }

    // Throwing an error that holds the executor runs no SQL with it.
    fn visit_throw_statement(&mut self, stmt: &oxc_ast::ast::ThrowStatement<'a>) {
        let Expression::NewExpression(error) = &stmt.argument else {
            return walk::walk_throw_statement(self, stmt);
        };
        self.visit_expression(&error.callee);
        for argument in &error.arguments {
            match argument.as_expression() {
                Some(value) => self.visit_quiet(value),
                None => self.visit_argument(argument),
            }
        }
    }

    fn visit_while_statement(&mut self, stmt: &oxc_ast::ast::WhileStatement<'a>) {
        self.visit_quiet(&stmt.test);
        self.visit_statement(&stmt.body);
    }

    fn visit_do_while_statement(&mut self, stmt: &oxc_ast::ast::DoWhileStatement<'a>) {
        self.visit_statement(&stmt.body);
        self.visit_quiet(&stmt.test);
    }

    fn visit_if_statement(&mut self, stmt: &oxc_ast::ast::IfStatement<'a>) {
        self.visit_quiet(&stmt.test);
        self.visit_statement(&stmt.consequent);
        if let Some(alt) = &stmt.alternate {
            self.visit_statement(alt);
        }
    }

    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.note_arguments_read(id.name.as_str());
        if let Some(super::body::ScopeBinding::Options(built)) =
            self.lookup_binding(id.name.as_str()).cloned()
        {
            self.mark_built_unresolved(&built, id.span);
        }
        if let Some(binding @ super::body::ScopeBinding::Statement(_)) = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|s| s.get_mut(id.name.as_str()))
        {
            *binding = super::body::ScopeBinding::Unknown;
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk_call(self, call);
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        if let Some(tracked) = resolve_tracked_expr(self, &tagged.tag) {
            self.record_direct(&tagged.tag, tracked, tagged.span);
        } else {
            self.visit_expression(&tagged.tag);
        }
        self.visit_template_literal(&tagged.quasi);
    }

    fn visit_function(&mut self, func: &Function<'a>, _flags: ScopeFlags) {
        self.walk_function_scoped(func);
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.walk_arrow_scoped(arrow);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.walk_block_scoped(&block.body);
    }

    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.walk_block_scoped(&block.body);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        self.walk_var_decl(decl);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.push_scope();
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        if let Some(test) = &stmt.test {
            self.visit_quiet(test);
        }
        if let Some(update) = &stmt.update {
            self.visit_expression(update);
        }
        self.visit_statement(&stmt.body);
        self.pop_scope();
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.push_scope();
        walk::walk_for_of_statement(self, stmt);
        self.pop_scope();
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.push_scope();
        walk::walk_for_in_statement(self, stmt);
        self.pop_scope();
    }

    fn visit_switch_case(&mut self, case: &SwitchCase<'a>) {
        if let Some(test) = &case.test {
            self.visit_expression(test);
        }
        self.walk_statements(&case.consequent);
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.push_scope();
        if let Some(param) = &clause.param {
            self.visit_binding_pattern(&param.pattern);
            self.record_shadowed_pattern(&param.pattern);
        }
        self.walk_statements(&clause.body.body);
        self.pop_scope();
    }
}
