//! A guard needs positive evidence. An empty list of SQL effects also describes
//! helpers that store an argument or replace one of its properties.
use super::body::BodySource;
use super::{HelperCallee, InventoryHelper, InventoryHelpers};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, BinaryOperator, BindingPattern, CallExpression, Expression, FormalParameters,
    Statement, UnaryOperator,
};

impl InventoryHelper {
    pub(super) fn prove_guard(
        params: &FormalParameters<'_>,
        body: &BodySource<'_, '_>,
        errors: &crate::fx::FxHashSet<u32>,
    ) -> bool {
        params.rest.is_none()
            && params.items.iter().all(|p| {
                matches!(p.pattern, BindingPattern::BindingIdentifier(_)) && p.initializer.is_none()
            })
            && match body {
                BodySource::Block(stmts) => {
                    !stmts.is_empty() && stmts.iter().all(|stmt| guard_statement(stmt, errors))
                }
                BodySource::Expression(expr) => boolean_result(expr),
            }
    }

    pub fn is_read_only_guard(&self) -> bool {
        self.read_only_guard
    }
}

impl InventoryHelpers {
    #[doc(hidden)]
    pub fn has_guard_candidates(&self) -> bool {
        !self.guard_candidates.is_empty()
    }

    pub fn guard_candidate(&self, span: (u32, u32)) -> Option<&HelperCallee> {
        self.guard_candidates.get(&span)
    }
}

fn guard_statement(stmt: &Statement<'_>, errors: &crate::fx::FxHashSet<u32>) -> bool {
    match stmt {
        Statement::BlockStatement(block) => {
            block.body.iter().all(|stmt| guard_statement(stmt, errors))
        }
        Statement::IfStatement(branch) => {
            test(&branch.test)
                && guard_statement(&branch.consequent, errors)
                && branch
                    .alternate
                    .as_ref()
                    .is_none_or(|stmt| guard_statement(stmt, errors))
        }
        Statement::ReturnStatement(ret) => ret.argument.as_ref().is_none_or(boolean_result),
        Statement::ThrowStatement(thrown) => match unwrap_ts_wrappers(&thrown.argument) {
            Expression::NewExpression(error) => {
                errors.contains(&error.span.start)
                    && error.arguments.iter().all(|arg| {
                        matches!(arg.as_expression(), Some(Expression::StringLiteral(_)))
                    })
            }
            Expression::StringLiteral(_) => true,
            _ => false,
        },
        _ => false,
    }
}

fn test(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(_) | Expression::NullLiteral(_) | Expression::StringLiteral(_) => {
            true
        }
        Expression::LogicalExpression(pair) => test(&pair.left) && test(&pair.right),
        other => boolean_result(other),
    }
}

// Returning a tested object itself would let the caller retain it.
fn boolean_result(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::BooleanLiteral(_) => true,
        Expression::UnaryExpression(op) => {
            op.operator == UnaryOperator::LogicalNot && test(&op.argument)
        }
        Expression::BinaryExpression(pair) => {
            matches!(
                pair.operator,
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
            ) && test(&pair.left)
                && test(&pair.right)
        }
        _ => false,
    }
}

impl super::super::ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_guard_candidate(&mut self, call: &CallExpression<'_>) {
        if call.optional
            || !call
                .arguments
                .iter()
                .filter_map(Argument::as_expression)
                .any(|arg| {
                    self.parameter_path(arg)
                        .is_some_and(|(start, _)| self.scoped.parameters.contains(start))
                })
        {
            return;
        }
        // Module helper collection excludes reassigned declarations. A nested
        // declaration can be reassigned even when its original body was pure.
        if let Some(callee @ (HelperCallee::Name(_) | HelperCallee::Member(..))) =
            self.resolve_inventory_callee(&call.callee)
        {
            self.inventory_helpers
                .guard_candidates
                .insert((call.span.start, call.span.end), callee);
        }
    }
}

// Keep the lexical decision at the constructor site. SQL name summaries
// intentionally combine bindings from unrelated scopes.
impl super::value_uses_scan::Scan<'_> {
    pub(super) fn record_builtin_error(&mut self, expr: &oxc_ast::ast::NewExpression<'_>) {
        let Expression::Identifier(id) = &expr.callee else {
            return;
        };
        let name = id.name.as_str();
        if matches!(
            name,
            "Error"
                | "TypeError"
                | "RangeError"
                | "ReferenceError"
                | "SyntaxError"
                | "URIError"
                | "EvalError"
        ) && self.lookup(name).is_none()
            && !self.reassigned.contains(name)
        {
            self.errors.insert(expr.span.start);
        }
    }
}
