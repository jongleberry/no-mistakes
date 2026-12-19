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
/// count, since a nested function returns for itself. Containers can also carry shared objects.
pub(super) fn seeded_accumulator_is_row(
    expression: Option<&Expression<'_>>,
    body: Option<&FunctionBody<'_>>,
    scoping: &Scoping,
    element: Option<SymbolId>,
    links: &super::links::Links,
    receiver: SymbolId,
) -> bool {
    let Some(element) = element else { return false };

    struct Scan<'s> {
        scoping: &'s Scoping,
        links: &'s super::links::Links,
        rows: std::collections::HashMap<SymbolId, SymbolId>,
        found: bool,
    }
    struct Returns<'s>(Scan<'s>);
    impl<'a> Visit<'a> for Returns<'_> {
        fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
        fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
        fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
            if let Some(argument) = &statement.argument {
                self.0.visit_expression(argument);
            }
        }

        fn visit_expression(&mut self, _: &Expression<'a>) {}
    }
    impl<'a> Visit<'a> for Scan<'_> {
        fn visit_expression(&mut self, expr: &Expression<'a>) {
            if self.found || self.links.scalar_read(expr, self.scoping, &self.rows) {
                return;
            }
            match super::unwrap_ts_wrappers(expr) {
                Expression::ConditionalExpression(c) => {
                    self.visit_expression(&c.consequent);
                    self.visit_expression(&c.alternate);
                }
                Expression::SequenceExpression(s) => {
                    if let Some(last) = s.expressions.last() {
                        self.visit_expression(last);
                    }
                }
                Expression::AssignmentExpression(a) if !a.operator.is_logical() => {
                    if a.operator.is_assign() {
                        self.visit_expression(&a.right);
                    }
                }
                Expression::BinaryExpression(_)
                | Expression::UnaryExpression(_)
                | Expression::TemplateLiteral(_) => {}
                value => oxc_ast_visit::walk::walk_expression(self, value),
            }
        }
        fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
            self.found |= self
                .scoping
                .get_reference(id.reference_id())
                .symbol_id()
                .is_some_and(|id| self.rows.contains_key(&id));
        }
    }
    let mut scan = Scan {
        scoping,
        links,
        rows: std::collections::HashMap::from([(element, receiver)]),
        found: false,
    };
    if let Some(expr) = expression {
        scan.visit_expression(expr);
    } else if let Some(body) = body {
        let mut returns = Returns(scan);
        returns.visit_function_body(body);
        return returns.0.found;
    }
    scan.found
}
