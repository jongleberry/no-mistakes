use oxc_ast::ast::{Statement, SwitchStatement};

// A local break can bypass even a later unconditional return.
#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Next,
    Exit,
    LocalBreak,
}

pub(crate) fn terminates(stmt: &Statement<'_>) -> bool {
    flow(stmt, false) == Flow::Exit
}

fn sequence(body: &[Statement<'_>], local: bool) -> Flow {
    body.iter()
        .map(|stmt| flow(stmt, local))
        .find(|f| *f != Flow::Next)
        .unwrap_or(Flow::Next)
}

fn alternatives(left: Flow, right: Flow) -> Flow {
    match (left, right) {
        (Flow::LocalBreak, _) | (_, Flow::LocalBreak) => Flow::LocalBreak,
        (Flow::Exit, Flow::Exit) => Flow::Exit,
        _ => Flow::Next,
    }
}

fn nested_switch(stmt: &SwitchStatement<'_>) -> Flow {
    let mut next = Flow::Next;
    for case in stmt.cases.iter().rev() {
        match sequence(&case.consequent, true) {
            Flow::Next => {}
            Flow::Exit => next = Flow::Exit,
            Flow::LocalBreak => return Flow::Next,
        }
        if next == Flow::Next {
            return Flow::Next;
        }
    }
    if stmt.cases.iter().any(|case| case.test.is_none()) {
        Flow::Exit
    } else {
        Flow::Next
    }
}

fn flow(stmt: &Statement<'_>, local: bool) -> Flow {
    match stmt {
        Statement::BreakStatement(_) if local => Flow::LocalBreak,
        Statement::BreakStatement(_)
        | Statement::ContinueStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::ReturnStatement(_) => Flow::Exit,
        Statement::BlockStatement(block) => sequence(&block.body, local),
        Statement::IfStatement(branch) => alternatives(
            flow(&branch.consequent, local),
            branch
                .alternate
                .as_ref()
                .map_or(Flow::Next, |alt| flow(alt, local)),
        ),
        Statement::SwitchStatement(inner) => nested_switch(inner),
        Statement::LabeledStatement(label) => match flow(&label.body, true) {
            Flow::LocalBreak => Flow::Next,
            result => result,
        },
        Statement::TryStatement(attempt) => {
            if let Some(finalizer) = &attempt.finalizer {
                let result = sequence(&finalizer.body, local);
                if result != Flow::Next {
                    return result;
                }
            }
            let body = sequence(&attempt.block.body, local);
            attempt.handler.as_ref().map_or(body, |catch| {
                alternatives(body, sequence(&catch.body.body, local))
            })
        }
        _ => Flow::Next,
    }
}
