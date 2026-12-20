use oxc_ast::ast::{Statement, SwitchStatement};

// A break bypasses the rest of a sequence until its target consumes it.
// Targets still pending at the case boundary leave the job switch.
#[derive(Default)]
struct Flow<'a> {
    next: bool,
    breaks: Vec<Option<&'a str>>,
    continues: Vec<Option<&'a str>>,
}

impl Flow<'_> {
    fn join(mut self, other: Self) -> Self {
        self.next |= other.next;
        self.breaks.extend(other.breaks);
        self.continues.extend(other.continues);
        self
    }

    fn consume_break(mut self, target: Option<&str>) -> Self {
        let before = self.breaks.len();
        self.breaks.retain(|label| *label != target);
        self.next |= before != self.breaks.len();
        self
    }

    fn consume_continue(mut self, target: Option<&str>) -> Self {
        let before = self.continues.len();
        self.continues.retain(|label| *label != target);
        self.next |= before != self.continues.len();
        self
    }
}

pub(crate) fn terminates(stmt: &Statement<'_>) -> bool {
    !flow(stmt).next
}

fn onward<'a>() -> Flow<'a> {
    Flow {
        next: true,
        ..Flow::default()
    }
}

fn sequence<'a>(body: &'a [Statement<'_>]) -> Flow<'a> {
    let mut result = onward();
    for stmt in body {
        if !result.next {
            break;
        }
        result.next = false;
        result = result.join(flow(stmt));
    }
    result
}

fn nested_switch<'a>(stmt: &'a SwitchStatement<'_>) -> Flow<'a> {
    let mut result = onward();
    // Every case can be entered directly. Only the last can fall off the end,
    // but breaks from any case can skip all subsequent cases.
    for case in &stmt.cases {
        result.next = false;
        result = result.join(sequence(&case.consequent));
    }
    result.next |= stmt.cases.iter().all(|case| case.test.is_some());
    result.consume_break(None)
}

fn loop_flow<'a>(body: &'a Statement<'_>, runs_once: bool) -> Flow<'a> {
    let mut result = flow(body).consume_break(None).consume_continue(None);
    result.next |= !runs_once;
    result
}

fn flow<'a>(stmt: &'a Statement<'_>) -> Flow<'a> {
    match stmt {
        Statement::BreakStatement(jump) => Flow {
            next: false,
            breaks: vec![jump.label.as_ref().map(|label| label.name.as_str())],
            continues: Vec::new(),
        },
        Statement::ContinueStatement(jump) => Flow {
            next: false,
            breaks: Vec::new(),
            continues: vec![jump.label.as_ref().map(|label| label.name.as_str())],
        },
        Statement::ThrowStatement(_) | Statement::ReturnStatement(_) => Flow::default(),
        Statement::BlockStatement(block) => sequence(&block.body),
        Statement::IfStatement(branch) => {
            flow(&branch.consequent).join(branch.alternate.as_ref().map_or_else(onward, flow))
        }
        Statement::SwitchStatement(inner) => nested_switch(inner),
        Statement::WhileStatement(stmt) => loop_flow(&stmt.body, false),
        Statement::ForStatement(stmt) => loop_flow(&stmt.body, false),
        Statement::ForInStatement(stmt) => loop_flow(&stmt.body, false),
        Statement::ForOfStatement(stmt) => loop_flow(&stmt.body, false),
        Statement::DoWhileStatement(stmt) => loop_flow(&stmt.body, true),
        Statement::LabeledStatement(label) => {
            let name = Some(label.label.name.as_str());
            flow(&label.body).consume_break(name).consume_continue(name)
        }
        Statement::TryStatement(attempt) => {
            let mut result = attempt
                .finalizer
                .as_ref()
                .map_or_else(onward, |block| sequence(&block.body));
            if !result.next {
                return result;
            }
            result.next = false;
            result = result.join(sequence(&attempt.block.body));
            if let Some(catch) = &attempt.handler {
                result = result.join(sequence(&catch.body.body));
            }
            result
        }
        _ => onward(),
    }
}
