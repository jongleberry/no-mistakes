use oxc_ast::ast::{ArrowFunctionExpression, BreakStatement, Function, Statement, SwitchStatement};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

/// Whether every path through the statements returns or throws, so that a
/// function with this body never falls through. A shape that is not proven,
/// such as a loop or a `switch` without `default`, counts as falling through.
pub(super) fn always_exits(statements: &[Statement<'_>]) -> bool {
    statements.iter().any(exits)
}

fn exits(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => always_exits(&block.body),
        Statement::IfStatement(branch) => branch
            .alternate
            .as_ref()
            .is_some_and(|alternate| exits(&branch.consequent) && exits(alternate)),
        Statement::SwitchStatement(switch) => switch_exits(switch),
        Statement::TryStatement(attempt) => {
            let finalizer = attempt.finalizer.as_ref();
            let handler = attempt.handler.as_ref();
            finalizer.is_some_and(|block| always_exits(&block.body))
                || (always_exits(&attempt.block.body)
                    && handler.is_none_or(|clause| always_exits(&clause.body.body)))
        }
        _ => false,
    }
}

/// Cases fall into one another, so without a `break` only the last one can
/// reach the end of the `switch`.
fn switch_exits(switch: &SwitchStatement<'_>) -> bool {
    let mut breaks = Breaks(false);
    breaks.visit_switch_statement(switch);
    !breaks.0
        && switch.cases.iter().any(|case| case.test.is_none())
        && switch
            .cases
            .last()
            .is_some_and(|case| always_exits(&case.consequent))
}

struct Breaks(bool);

impl<'a> Visit<'a> for Breaks {
    fn visit_break_statement(&mut self, _: &BreakStatement<'a>) {
        self.0 = true;
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}
