use oxc_ast::ast::{
    ArrowFunctionExpression, BindingPattern, Expression, FormalParameters, Function, FunctionBody,
    ReturnStatement,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};
use oxc_syntax::scope::ScopeFlags;

/// A bare reducer element can flow directly into its accumulator. Destructured
/// bindings are tracked separately for writes through their members.
pub(super) fn param_symbols(params: &FormalParameters<'_>) -> Vec<Option<SymbolId>> {
    params
        .items
        .iter()
        .map(|param| match &param.pattern {
            BindingPattern::BindingIdentifier(id) => id.symbol_id.get(),
            _ => None,
        })
        .collect()
}

/// Whether a callback parameter at `index` can be one of the array's rows.
/// Iteration methods hand the element as the first parameter. A reducer hands
/// it as the second; its accumulator starts as the first row only when the
/// reduce is unseeded. A sort comparator is handed two rows. An unknown
/// method's parameters may all carry rows.
pub(super) fn row_parameter(method: &str, index: usize, seeded: bool) -> bool {
    match method {
        "reduce" | "reduceRight" => index == 1 || (index == 0 && !seeded),
        "sort" => index <= 1,
        "every" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap"
        | "forEach" | "map" | "some" => index == 0,
        _ => true,
    }
}

/// Whether a callback parameter at `index` is the array the method iterates:
/// iteration methods pass it third, reducers fourth.
pub(super) fn array_parameter(method: &str, index: usize) -> bool {
    match method {
        "reduce" | "reduceRight" => index == 3,
        "every" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap"
        | "forEach" | "map" | "some" => index == 2,
        _ => false,
    }
}

/// Whether a seeded reducer's accumulator can become one of the array's rows
/// because the callback returns its element. The expression form is the return
/// value itself; in a block body only the reducer's own return statements
/// count, since a nested function returns for itself. Only values that can be the element itself count.
pub(super) fn seeded_accumulator_is_row(
    expression: Option<&Expression<'_>>,
    body: Option<&FunctionBody<'_>>,
    scoping: &Scoping,
    element: Option<SymbolId>,
) -> bool {
    let Some(element) = element else { return false };
    if let Some(expression) = expression {
        return references(expression, scoping, element);
    }
    let Some(body) = body else { return false };
    struct Scan<'s> {
        scoping: &'s Scoping,
        element: SymbolId,
        found: bool,
    }
    impl<'a> Visit<'a> for Scan<'_> {
        fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
        fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
        fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
            if let Some(argument) = &statement.argument {
                self.found = self.found || references(argument, self.scoping, self.element);
            }
        }
    }
    let mut scan = Scan {
        scoping,
        element,
        found: false,
    };
    scan.visit_function_body(body);
    scan.found
}

fn references(expression: &Expression<'_>, scoping: &Scoping, symbol: SymbolId) -> bool {
    let returns = |value| references(value, scoping, symbol);
    match no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers(expression) {
        Expression::Identifier(id) => {
            scoping.get_reference(id.reference_id()).symbol_id() == Some(symbol)
        }
        Expression::ConditionalExpression(c) => returns(&c.consequent) || returns(&c.alternate),
        Expression::LogicalExpression(l) => returns(&l.left) || returns(&l.right),
        Expression::AssignmentExpression(a)
            if a.operator == oxc_ast::ast::AssignmentOperator::Assign =>
        {
            returns(&a.right)
        }
        Expression::SequenceExpression(s) => s.expressions.last().is_some_and(returns),
        _ => false,
    }
}
