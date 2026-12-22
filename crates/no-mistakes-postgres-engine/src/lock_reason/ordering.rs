use super::Collector;
use oxc_ast::ast::{BlockStatement, CatchClause, PropertyDefinition, Statement, SwitchCase};
use oxc_span::{GetSpan, Span};
use oxc_syntax::identifier::is_white_space;

/// A statement or control-flow clause range for ordering waiver lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderingStatement {
    pub start: u32,
    pub end: u32,
    /// Control-flow body `(body_start, body_end)` inside this construct, if any.
    pub body: Option<(u32, u32)>,
    /// True when `(start, end)` defines an enclosing statement or clause boundary.
    pub is_statement: bool,
}

impl OrderingStatement {
    pub const fn sort_key(&self) -> (u32, std::cmp::Reverse<u32>, u8) {
        (
            self.start,
            std::cmp::Reverse(self.end),
            self.is_statement as u8,
        )
    }
}

impl<'a> Collector<'_> {
    pub(super) fn leading_comment_start(&self, mut start: u32) -> u32 {
        // Only trivia may separate a reason from the node it introduces.
        let end = self
            .comments
            .partition_point(|comment| comment.span.end <= start);
        let mut leading = start;
        let mut inline = true;
        for comment in self.comments[..end].iter().rev() {
            let gap = &self.source[comment.span.end as usize..start as usize];
            if !gap.trim().is_empty() {
                break;
            }
            inline &= !gap.contains('\n');
            start = comment.span.start;
            if inline || comment.preceded_by_newline() {
                leading = start;
            }
        }
        leading
    }

    pub(super) fn trailing_comment_end(&self, mut end: u32) -> u32 {
        // Stop before any delimiter in the gap so later tokens keep their comments.
        let first = self
            .comments
            .partition_point(|comment| comment.span.start < end);
        for comment in &self.comments[first..] {
            let gap = &self.source[end as usize..comment.span.start as usize];
            if !gap.chars().all(is_white_space) {
                break;
            }
            end = comment.span.end;
        }
        end
    }

    fn body_range(&self, body: &Statement<'a>) -> (u32, u32) {
        let span = body.span();
        if matches!(body, Statement::BlockStatement(_)) {
            (span.start, span.end)
        } else {
            (self.leading_comment_start(span.start), span.end)
        }
    }

    pub(super) fn record_statement(&mut self, statement: &Statement<'a>) {
        let Span { start, end, .. } = statement.span();
        let semi = end > start && self.source.as_bytes()[end as usize - 1] == b';';
        if semi {
            self.syntax.semicolons.push(end - 1);
        }
        if matches!(statement, Statement::BlockStatement(_)) {
            return;
        }
        let stmt_end = end - u32::from(semi);
        let body = match statement {
            Statement::IfStatement(stmt) => {
                if let Some(alt) = &stmt.alternate {
                    if !matches!(
                        alt,
                        Statement::IfStatement(_) | Statement::BlockStatement(_)
                    ) {
                        let alt_body = self.body_range(alt);
                        self.syntax.ordering_statements.push(OrderingStatement {
                            start: alt_body.0,
                            end: alt_body.1,
                            body: Some(alt_body),
                            is_statement: false,
                        });
                    }
                }
                Some(self.body_range(&stmt.consequent))
            }
            Statement::ForStatement(stmt) => Some(self.body_range(&stmt.body)),
            Statement::ForInStatement(stmt) => Some(self.body_range(&stmt.body)),
            Statement::ForOfStatement(stmt) => Some(self.body_range(&stmt.body)),
            Statement::WhileStatement(stmt) => Some(self.body_range(&stmt.body)),
            Statement::DoWhileStatement(stmt) => Some(self.body_range(&stmt.body)),
            Statement::WithStatement(stmt) => Some(self.body_range(&stmt.body)),
            Statement::SwitchStatement(stmt) => Some((
                self.trailing_comment_end(stmt.discriminant.span().end),
                stmt.span.end,
            )),
            _ => None,
        };
        self.syntax.ordering_statements.push(OrderingStatement {
            start,
            end: stmt_end,
            body,
            is_statement: true,
        });
    }

    pub(super) fn record_block(&mut self, block: &BlockStatement<'a>) {
        self.syntax.ordering_statements.push(OrderingStatement {
            start: block.span.start,
            end: block.span.end,
            body: Some((block.span.start, block.span.end)),
            is_statement: false,
        });
    }

    pub(super) fn record_switch_case(&mut self, case: &SwitchCase<'a>) {
        let header_end = case
            .test
            .as_ref()
            .map_or(case.span.start, |expr| expr.span().end);
        let body_start = self.trailing_comment_end(header_end);
        self.syntax.ordering_statements.push(OrderingStatement {
            start: case.span.start,
            end: case.span.end,
            body: Some((body_start, case.span.end)),
            is_statement: case.test.is_some(),
        });
    }

    pub(super) fn record_catch_clause(&mut self, clause: &CatchClause<'a>) {
        let body = (clause.body.span.start, clause.body.span.end);
        self.syntax.ordering_statements.push(OrderingStatement {
            start: clause.span.start,
            end: clause.span.end,
            body: Some(body),
            is_statement: true,
        });
    }

    pub(super) fn record_property(&mut self, field: &PropertyDefinition<'a>) {
        self.syntax.ordering_statements.push(OrderingStatement {
            start: field.span.start,
            end: field.span.end,
            body: None,
            is_statement: true,
        });
    }
}
