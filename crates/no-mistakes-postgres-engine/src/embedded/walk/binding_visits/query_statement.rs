use super::{ast, resolve, ScopeVisitor};

// Scope setup classifies stored statements before the walk has confirmed
// which awaits are executors. Reclassify the helper at its declaration,
// when its argument reads have the same evidence as an inline call.
impl ScopeVisitor<'_> {
    pub(super) fn refresh_query_statement(&mut self, declaration: &ast::VariableDeclarator<'_>) {
        use crate::embedded::helpers::sentinel;
        if !self.declaring_plain_const || self.query_results.is_empty() {
            return;
        }
        let (ast::BindingPattern::BindingIdentifier(id), Some(init)) =
            (&declaration.id, &declaration.init)
        else {
            return;
        };
        let ast::Expression::CallExpression(call) = init.get_inner_expression() else {
            return;
        };
        let ast::Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return;
        };
        if !self.is_hole_helper(callee.name.as_str())
            || !call.arguments.iter().any(|arg| {
                arg.as_expression()
                    .and_then(crate::embedded::tags::fragments::Read::of)
                    .is_some_and(|read| {
                        self.functions
                            .imported_sql_tags()
                            .query_data(&read, &self.query_results)
                            .is_some()
                    })
            })
        {
            return;
        }
        let (sql, kind) = resolve::compose::classify_init(init, true, self);
        if sql.as_deref().is_some_and(sentinel::is_bare) {
            if let Some(binding) = self
                .scopes
                .last_mut()
                .and_then(|scope| scope.get_mut(id.name.as_str()))
            {
                binding.sql = sql;
                binding.kind = kind;
            }
        }
    }
}
