use super::{CallableId, ScopedHandle, ScopedHandles};
use oxc_ast::ast::Statement;
use oxc_span::GetSpan;
use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Frame {
    owner: Option<CallableId>,
    may_hoist: bool,
    start: u32,
    repeats: bool,
    arms: Option<(u32, Range<u32>)>,
}

impl ScopedHandles {
    pub(in super::super) fn leave_statement(&mut self) {
        self.statements.pop();
    }

    pub(in super::super) fn enter_statement(
        &mut self,
        statement: &Statement<'_>,
        owner: Option<CallableId>,
    ) {
        let arms = match statement {
            Statement::IfStatement(branch) => branch.alternate.as_ref().map(|other| {
                let span = other.span();
                (branch.consequent.span().start, span.start..span.end)
            }),
            _ => None,
        };
        self.statements.push(Frame {
            owner,
            may_hoist: matches!(
                statement,
                Statement::FunctionDeclaration(_)
                    | Statement::ExportNamedDeclaration(_)
                    | Statement::ExportDefaultDeclaration(_)
            ),
            start: statement.span().start,
            repeats: matches!(
                statement,
                Statement::ForStatement(_)
                    | Statement::ForInStatement(_)
                    | Statement::ForOfStatement(_)
                    | Statement::WhileStatement(_)
                    | Statement::DoWhileStatement(_)
            ),
            arms,
        });
    }
}

// Exclude the entire escape statement: a call can start before its arguments
// execute. A previous iteration can reach even the first statement of a loop,
// unless that iteration acquired a different handle. The opposite arm of an
// enclosing if remains independent until the branches join.
impl ScopedHandle {
    pub(super) fn record_escape(
        &mut self,
        statements: &[Frame],
        offset: u32,
        method_callback: Option<CallableId>,
    ) {
        let excluded = match method_callback {
            Some(callback) => self.captured_callers.entry(callback).or_default(),
            None => &mut self.excluded,
        };
        let begin = self.after_begin;
        // A capture can first run when its enclosing expression is evaluated.
        // Only statements in the handle's owner order that evaluation. A declaration
        // may already have run through a hoisted binding.
        let statements = match statements
            .iter()
            .rposition(|frame| frame.owner == self.owner)
        {
            Some(index) if !statements[index].may_hoist => &statements[..=index],
            _ => &[],
        };
        let mut start = statements.last().map_or(begin, |frame| frame.start);
        let mut limit = self.scope_end;
        for frame in statements.iter().filter(|frame| frame.start >= begin) {
            if frame.repeats {
                start = frame.start;
                break;
            }
            if let Some((then, other)) = &frame.arms {
                if (*then..other.start).contains(&offset) {
                    excluded.push(other.end..limit);
                    limit = other.start;
                }
            }
        }
        excluded.push(start..limit);
    }
}
