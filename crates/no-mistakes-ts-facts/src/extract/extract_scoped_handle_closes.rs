use super::{direct_call, static_method, ScopedHandles};
use oxc_ast::ast::{
    ArrowFunctionExpression, BreakStatement, CallExpression, ContinueStatement, Expression,
    Function, IdentifierReference, LabeledStatement, Statement, ThrowStatement, TryStatement,
};
use oxc_ast::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

pub(super) fn register(handles: &mut ScopedHandles, scope: usize, statements: &[Statement<'_>]) {
    let Some(bindings) = handles.bindings.get(&scope) else {
        return;
    };
    let mut last_exit = None;
    for statement in statements {
        let mut closes = Vec::new();
        collect_awaited_closes(statement, &mut closes);
        for (id, call) in closes {
            if let Some(handle) = bindings
                .get(id.name.as_str())
                .and_then(|offset| handles.starts.get_mut(offset))
            {
                if call.span.start >= handle.after_begin && handle.close.is_none() {
                    handle.uncertain |= last_exit.is_some_and(|end| end > handle.after_begin);
                    handle.close = Some((call.span.start, call.span.end));
                }
            }
        }
        let mut exits = Exits::default();
        exits.visit_statement(statement);
        if exits.abrupt {
            last_exit = Some(statement.span().end);
        }
    }
}

fn collect_awaited_closes<'a, 'src>(
    statement: &'a Statement<'src>,
    out: &mut Vec<(&'a IdentifierReference<'src>, &'a CallExpression<'src>)>,
) {
    let Statement::ExpressionStatement(statement) = statement else {
        return;
    };
    if let Expression::AssignmentExpression(assignment) =
        statement.expression.get_inner_expression()
    {
        if assignment.operator.is_assign() {
            collect_unconditional_awaited_closes(&assignment.right, out);
        }
        return;
    }
    collect_unconditional_awaited_closes(&statement.expression, out);
}

fn collect_unconditional_awaited_closes<'a, 'src>(
    expr: &'a Expression<'src>,
    out: &mut Vec<(&'a IdentifierReference<'src>, &'a CallExpression<'src>)>,
) {
    let inner = expr.get_inner_expression();
    if let Expression::SequenceExpression(sequence) = inner {
        for operand in &sequence.expressions {
            collect_unconditional_awaited_closes(operand, out);
        }
        return;
    }
    if let Some((call, true)) = direct_call(inner) {
        if let Some((id, true)) = static_method(call) {
            out.push((id, call));
        }
    }
}

#[derive(Default)]
struct Exits {
    abrupt: bool,
    loops: usize,
    switches: usize,
    caught: usize,
    labels: Vec<String>,
}

impl<'a> Visit<'a> for Exits {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.loops += usize::from(loop_kind(kind));
        self.switches += usize::from(matches!(kind, AstKind::SwitchStatement(_)));
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        self.loops -= usize::from(loop_kind(kind));
        self.switches -= usize::from(matches!(kind, AstKind::SwitchStatement(_)));
    }

    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if !self.abrupt {
            walk::walk_statement(self, statement);
        }
    }

    fn visit_break_statement(&mut self, statement: &BreakStatement<'a>) {
        self.abrupt |=
            statement
                .label
                .as_ref()
                .map_or(self.loops == 0 && self.switches == 0, |label| {
                    !self
                        .labels
                        .iter()
                        .any(|active| active == label.name.as_str())
                });
    }

    fn visit_continue_statement(&mut self, statement: &ContinueStatement<'a>) {
        self.abrupt |= statement.label.as_ref().map_or(self.loops == 0, |label| {
            !self
                .labels
                .iter()
                .any(|active| active == label.name.as_str())
        });
    }

    fn visit_labeled_statement(&mut self, statement: &LabeledStatement<'a>) {
        self.labels.push(statement.label.name.to_string());
        self.visit_statement(&statement.body);
        self.labels.pop();
    }

    fn visit_throw_statement(&mut self, _: &ThrowStatement<'a>) {
        self.abrupt |= self.caught == 0;
    }

    fn visit_try_statement(&mut self, statement: &TryStatement<'a>) {
        let catches = usize::from(statement.handler.is_some());
        self.caught += catches;
        self.visit_block_statement(&statement.block);
        self.caught -= catches;
        if let Some(handler) = &statement.handler {
            self.visit_catch_clause(handler);
        }
        if let Some(finalizer) = &statement.finalizer {
            self.visit_block_statement(finalizer);
        }
    }

    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}

fn loop_kind(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_)
    )
}
