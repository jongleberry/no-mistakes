use super::Tail;
use crate::flow_index::FlowIndex;
use crate::native_retry::{after, branches, Exit, Path};
use crate::ts::literals::unwrap_ast;
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;

// Evaluate each suffix once. A throw resumes at the nearest handler, while
// a switch break resumes after the switch, even inside a nested block.
#[derive(Clone, Copy)]
struct Targets {
    next: Path,
    thrown: Path,
    broken: Path,
}

pub(super) fn finish(
    flow: &FlowIndex,
    pending: &str,
    response: Option<&str>,
    outer: &[Tail<'_, '_>],
) -> Path {
    let mut uses = Uses {
        flow,
        pending,
        response,
        found: false,
    };
    let mut targets = Targets {
        next: after(false, Exit::Success),
        thrown: after(false, Exit::Failure),
        broken: Path::Preserve,
    };
    for tail in outer {
        match tail {
            Tail::Body(body) => targets.next = uses.block(body, targets),
            Tail::Catch(body) => targets.thrown = uses.block(body, targets),
        }
    }
    targets.next
}

struct Uses<'a> {
    flow: &'a FlowIndex,
    pending: &'a str,
    response: Option<&'a str>,
    found: bool,
}

impl<'a> Visit<'a> for Uses<'_> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.found |= id.name == self.pending || Some(id.name.as_str()) == self.response;
    }
}

impl Uses<'_> {
    fn block(&mut self, body: &[Statement<'_>], mut targets: Targets) -> Path {
        for stmt in body.iter().rev() {
            targets.next = self.statement(stmt, targets);
        }
        targets.next
    }

    fn statement(&mut self, stmt: &Statement<'_>, t: Targets) -> Path {
        let exit = match stmt {
            Statement::ThrowStatement(_) => return t.thrown,
            Statement::BreakStatement(b) if b.label.is_none() => return t.broken,
            Statement::BlockStatement(b) => return self.block(&b.body, t),
            Statement::TryStatement(b) => {
                let mut inner = t;
                if let Some(f) = &b.finalizer {
                    inner.next = self.block(&f.body, t);
                }
                if let Some(c) = &b.handler {
                    inner.thrown = self.block(&c.body.body, inner);
                }
                return self.block(&b.block.body, inner);
            }
            Statement::SwitchStatement(s) => {
                let mut arm = Targets {
                    broken: t.next,
                    ..t
                };
                let mut result = None;
                for case in s.cases.iter().rev() {
                    arm.next = self.block(&case.consequent, arm);
                    result = Some(result.map_or(arm.next, |other| branches(arm.next, other)));
                }
                let path = result.unwrap_or(t.next);
                return if s.cases.iter().any(|c| c.test.is_none()) {
                    path
                } else {
                    branches(path, t.next)
                };
            }
            Statement::IfStatement(i) => {
                if nonempty(self.flow, &i.test, self.pending) {
                    return self.statement(&i.consequent, t);
                }
                self.found = false;
                self.visit_expression(&i.test);
                if self.found {
                    return Path::Preserve;
                }
                return branches(
                    self.statement(&i.consequent, t),
                    i.alternate
                        .as_ref()
                        .map_or(t.next, |a| self.statement(a, t)),
                );
            }
            Statement::ReturnStatement(r) => match r.argument.as_ref().map(unwrap_ast) {
                Some(Expression::Identifier(v))
                    if v.name == self.pending || Some(v.name.as_str()) == self.response =>
                {
                    return Path::Return
                }
                Some(Expression::CallExpression(c)) if reject(self.flow, &c.callee) => {
                    Exit::Failure
                }
                _ => Exit::Success,
            },
            _ => Exit::Next(t.next),
        };
        self.found = false;
        self.visit_statement(stmt);
        after(self.found, exit)
    }
}

fn reject(flow: &FlowIndex, callee: &Expression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ast(callee) else {
        return false;
    };
    member.property.name == "reject" && flow.timers.global(unwrap_ast(&member.object), "Promise")
}

fn nonempty(flow: &FlowIndex, test: &Expression<'_>, id: &str) -> bool {
    use oxc_syntax::operator::{BinaryOperator, LogicalOperator};
    match unwrap_ast(test) {
        Expression::Identifier(v) => v.name == id,
        Expression::LogicalExpression(e) if e.operator == LogicalOperator::And => {
            nonempty(flow, &e.left, id) && nonempty(flow, &e.right, id)
        }
        Expression::BinaryExpression(e)
            if e.operator == BinaryOperator::GreaterThan
                && matches!(&e.right,Expression::NumericLiteral(n) if n.value==0.) =>
        {
            matches!(unwrap_ast(&e.left), Expression::StaticMemberExpression(_))
                && nonempty(flow, &e.left, id)
        }
        Expression::StaticMemberExpression(m) if m.property.name == "length" => {
            matches!(unwrap_ast(&m.object), Expression::CallExpression(c)
                if matches!(unwrap_ast(&c.callee),Expression::StaticMemberExpression(keys)
                    if keys.property.name=="keys" && flow.timers.global(&keys.object,"Object"))
                && matches!(c.arguments.as_slice(),[arg] if arg.as_expression().is_some_and(|e|e.is_specific_id(id))))
        }
        _ => false,
    }
}
