use oxc_ast::ast::{Statement, SwitchStatement};

// A break bypasses the rest of a sequence until its target consumes it.
// Targets still pending at the case boundary leave the job switch.
#[derive(Default)]
struct Flow<'a> {
    next: bool,
    breaks: Vec<Option<&'a str>>,
}

impl Flow<'_> {
    fn join(mut self, other: Self) -> Self {
        self.next |= other.next;
        self.breaks.extend(other.breaks);
        self
    }

    fn consume(mut self, target: Option<&str>) -> Self {
        let before = self.breaks.len();
        self.breaks.retain(|label| *label != target);
        self.next |= before != self.breaks.len();
        self
    }
}

pub(crate) fn terminates(stmt: &Statement<'_>) -> bool {
    !flow(stmt).next
}

fn onward<'a>() -> Flow<'a> {
    Flow {
        next: true,
        breaks: Vec::new(),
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
    result.consume(None)
}

fn flow<'a>(stmt: &'a Statement<'_>) -> Flow<'a> {
    match stmt {
        Statement::BreakStatement(jump) => Flow {
            next: false,
            breaks: vec![jump.label.as_ref().map(|label| label.name.as_str())],
        },
        Statement::ContinueStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::ReturnStatement(_) => Flow::default(),
        Statement::BlockStatement(block) => sequence(&block.body),
        Statement::IfStatement(branch) => {
            flow(&branch.consequent).join(branch.alternate.as_ref().map_or_else(onward, flow))
        }
        Statement::SwitchStatement(inner) => nested_switch(inner),
        Statement::LabeledStatement(label) => {
            flow(&label.body).consume(Some(label.label.name.as_str()))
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
