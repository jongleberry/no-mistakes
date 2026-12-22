use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_calls::walk_call;
use super::model::InventoryEffect;
use super::sql_literal::static_tagged_sql;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, BinaryExpression, BinaryOperator, BlockStatement, CallExpression,
    CatchClause, ConditionalExpression, DoWhileStatement, Expression, ForInStatement,
    ForOfStatement, ForStatement, Function, IdentifierReference, IfStatement, StaticBlock,
    StaticMemberExpression, SwitchCase, TSType, TaggedTemplateExpression, UnaryExpression,
    UnaryOperator, VariableDeclaration, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

impl<'a> BodyWalker<'a, '_> {
    pub(super) fn walk_test_expr(&mut self, expr: &Expression<'a>) {
        if resolve_tracked_expr(self, expr).is_none() {
            self.visit_expression(expr);
        }
    }
}

impl<'a> Visit<'a> for BodyWalker<'a, '_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if self.is_rest_name(id.name.as_str()) {
            self.helper.rest_uses.push((id.span.start, id.span.end));
        }
        if let Some(tracked) = self.lookup_tracked(id.name.as_str()).cloned() {
            self.mark_unresolved(tracked.origin, id.span);
        }
    }

    // A bound value like options.id does not expose options.query.
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if let Some((origin, _)) = resolve_tracked_expr(self, &member.object).and_then(|base| {
            base.origin
                .member(member.property.name.as_str(), base.callable_only)
        }) {
            self.mark_unresolved(origin, member.span);
        } else {
            walk::walk_static_member_expression(self, member);
        }
    }

    fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
        if !matches!(
            unary.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof
        ) || resolve_tracked_expr(self, &unary.argument).is_none()
        {
            walk::walk_unary_expression(self, unary);
        }
    }

    fn visit_binary_expression(&mut self, bin: &BinaryExpression<'a>) {
        if is_nullish_comparison(bin) {
            self.walk_test_expr(&bin.left);
            self.walk_test_expr(&bin.right);
        } else {
            walk::walk_binary_expression(self, bin);
        }
    }

    fn visit_conditional_expression(&mut self, cond: &ConditionalExpression<'a>) {
        self.walk_test_expr(&cond.test);
        self.visit_expression(&cond.consequent);
        self.visit_expression(&cond.alternate);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk_call(self, call);
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        if let Some(tracked) = resolve_tracked_expr(self, &tagged.tag) {
            let fallback_sql = static_tagged_sql(tagged, self.ctx.options);
            self.helper.effects.push(InventoryEffect::DirectSql {
                origin: tracked.origin,
                call_span: (tagged.span.start, tagged.span.end),
                fallback_sql,
            });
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

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.walk_test_expr(&stmt.test);
        self.visit_statement(&stmt.consequent);
        if let Some(alt) = &stmt.alternate {
            self.visit_statement(alt);
        }
    }

    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        self.walk_test_expr(&stmt.test);
        self.visit_statement(&stmt.body);
    }

    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        self.visit_statement(&stmt.body);
        self.walk_test_expr(&stmt.test);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.push_scope();
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        if let Some(test) = &stmt.test {
            self.walk_test_expr(test);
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

fn is_nullish_comparison(bin: &BinaryExpression<'_>) -> bool {
    matches!(
        bin.operator,
        BinaryOperator::Equality
            | BinaryOperator::Inequality
            | BinaryOperator::StrictEquality
            | BinaryOperator::StrictInequality
    ) && (is_nullish(&bin.left) || is_nullish(&bin.right))
}

fn is_nullish(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        _ => false,
    }
}
