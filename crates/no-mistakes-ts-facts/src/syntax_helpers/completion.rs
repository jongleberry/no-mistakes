use oxc_ast::ast::{Expression, Statement};

/// Does execution leave the statement without reaching its successor?
pub fn statement_always_exits(statement: &Statement<'_>) -> bool {
    !Completion::default().statement(statement)
}

/// Only abrupt transfers to enclosing constructs need to survive a block.
/// A switch consumes local breaks but passes continues to its enclosing loop.
#[derive(Default)]
struct Completion<'a> {
    breaks: Vec<Option<&'a str>>,
    continues: Vec<Option<&'a str>>,
}

impl<'a> Completion<'a> {
    fn sequence(&mut self, body: &'a [Statement<'_>]) -> bool {
        body.iter().all(|s| self.statement(s))
    }

    fn statement(&mut self, statement: &'a Statement<'_>) -> bool {
        match statement {
            Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => false,
            Statement::BlockStatement(block) => self.sequence(&block.body),
            Statement::BreakStatement(jump) => {
                self.breaks
                    .push(jump.label.as_ref().map(|l| l.name.as_str()));
                false
            }
            Statement::ContinueStatement(jump) => {
                self.continues
                    .push(jump.label.as_ref().map(|l| l.name.as_str()));
                false
            }
            Statement::IfStatement(branch) => {
                let known = crate::extract::literal_truthiness(&branch.test);
                let yes = known != Some(false) && self.statement(&branch.consequent);
                let no = known != Some(true)
                    && branch.alternate.as_ref().is_none_or(|s| self.statement(s));
                yes || no
            }
            Statement::SwitchStatement(switch) => {
                let start = self.breaks.len();
                let mut end = false;
                // Each case can be entered directly. Only the last can fall out.
                for case in &switch.cases {
                    end = self.sequence(&case.consequent);
                }
                let broken = take(&mut self.breaks, start, None);
                broken || end || !switch.cases.iter().any(|c| c.test.is_none())
            }
            Statement::LabeledStatement(label) => {
                let start = self.breaks.len();
                let jump_start = self.continues.len();
                let end = self.statement(&label.body);
                let continued = take(
                    &mut self.continues,
                    jump_start,
                    Some(label.label.name.as_str()),
                );
                // Only a do-while can require a first iteration and still
                // reach its successor via the condition after a continue.
                let mut target = &label.body;
                while let Statement::LabeledStatement(next) = target {
                    target = &next.body;
                }
                let end = end
                    || (continued
                        && matches!(target, Statement::DoWhileStatement(s) if !truth(&s.test)));
                take(&mut self.breaks, start, Some(label.label.name.as_str())) || end
            }
            Statement::TryStatement(attempt) => {
                // An abrupt finally supersedes even a pending break.
                if attempt
                    .finalizer
                    .as_ref()
                    .is_some_and(|f| !self.sequence(&f.body))
                {
                    return false;
                }
                let normal = self.sequence(&attempt.block.body);
                let caught = attempt
                    .handler
                    .as_ref()
                    .is_some_and(|h| self.sequence(&h.body.body));
                normal || caught
            }
            Statement::WhileStatement(s) => self.loop_body(&s.body, truth(&s.test), false),
            Statement::ForStatement(s) => {
                self.loop_body(&s.body, s.test.as_ref().is_none_or(truth), false)
            }
            Statement::DoWhileStatement(s) => self.loop_body(&s.body, truth(&s.test), true),
            Statement::ForInStatement(s) => self.loop_body(&s.body, false, false),
            Statement::ForOfStatement(s) => self.loop_body(&s.body, false, false),
            _ => true,
        }
    }

    fn loop_body(&mut self, body: &'a Statement<'_>, endless: bool, runs_once: bool) -> bool {
        let breaks = self.breaks.len();
        let jump_start = self.continues.len();
        let end = self.statement(body);
        let continued = take(&mut self.continues, jump_start, None);
        let broken = take(&mut self.breaks, breaks, None);
        broken || (!endless && (!runs_once || end || continued))
    }
}

fn truth(test: &Expression<'_>) -> bool {
    crate::extract::literal_truthiness(test) == Some(true)
}

fn take(jumps: &mut Vec<Option<&str>>, start: usize, target: Option<&str>) -> bool {
    let len = jumps.len();
    for i in (start..len).rev() {
        if jumps[i] == target {
            jumps.swap_remove(i);
        }
    }
    jumps.len() < len
}
