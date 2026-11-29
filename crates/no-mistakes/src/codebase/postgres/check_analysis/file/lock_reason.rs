use oxc_ast::ast::{CallExpression, Program, Statement};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

#[derive(Default)]
pub(crate) struct LockReasonSyntax {
    pub(crate) semicolons: Vec<u32>,
    pub(crate) call_ends: crate::fx::FxHashMap<u32, u32>,
}

impl LockReasonSyntax {
    pub(crate) fn collect(source: &str, program: &Program<'_>) -> Self {
        let mut visitor = Collector {
            source: source.as_bytes(),
            syntax: Self::default(),
        };
        visitor.visit_program(program);
        visitor.syntax.semicolons.sort_unstable();
        visitor.syntax.semicolons.dedup();
        visitor.syntax
    }
}

struct Collector<'s> {
    source: &'s [u8],
    syntax: LockReasonSyntax,
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if let Some(end) = statement.span().end.checked_sub(1) {
            if self.source.get(end as usize) == Some(&b';') {
                self.syntax.semicolons.push(end);
            }
        }
        walk::walk_statement(self, statement);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.syntax
            .call_ends
            .entry(call.span.start)
            .and_modify(|end| *end = (*end).max(call.span.end))
            .or_insert(call.span.end);
        walk::walk_call_expression(self, call);
    }
}
