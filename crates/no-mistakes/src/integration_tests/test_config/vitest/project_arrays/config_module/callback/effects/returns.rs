use oxc_ast::ast::{ArrowFunctionExpression, Function, FunctionBody, ReturnStatement};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

/// `return` statements of this function, without those of nested functions.
pub(in super::super) fn return_count(body: &FunctionBody<'_>) -> usize {
    let mut returns = Returns(0);
    walk::walk_function_body(&mut returns, body);
    returns.0
}

struct Returns(usize);

impl<'a> Visit<'a> for Returns {
    fn visit_return_statement(&mut self, _statement: &ReturnStatement<'a>) {
        self.0 += 1;
    }
    fn visit_function(&mut self, _function: &Function<'a>, _flags: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}
}
