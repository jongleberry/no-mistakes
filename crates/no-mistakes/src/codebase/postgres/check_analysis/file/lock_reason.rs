use oxc_ast::ast::{ArrowFunctionExpression, CallExpression, Function, Program, Statement};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;

#[derive(Default)]
pub(crate) struct LockReasonSyntax {
    pub(crate) semicolons: Vec<u32>,
    pub(crate) call_ends: crate::fx::FxHashMap<u32, u32>,
    pub(crate) function_scope_changes: Vec<(u32, Option<u32>)>,
}

impl LockReasonSyntax {
    pub(crate) fn collect(source: &str, program: &Program<'_>) -> Self {
        let mut visitor = Collector {
            source: source.as_bytes(),
            syntax: Self::default(),
            function_scope: None,
        };
        visitor.visit_program(program);
        visitor.syntax.semicolons.sort_unstable();
        visitor.syntax.semicolons.dedup();
        visitor
            .syntax
            .function_scope_changes
            .sort_by_key(|&(offset, _)| offset);
        visitor.syntax
    }
}

struct Collector<'s> {
    source: &'s [u8],
    syntax: LockReasonSyntax,
    function_scope: Option<u32>,
}

impl Collector<'_> {
    fn visit_in_function_scope(&mut self, span: Span, visit: impl FnOnce(&mut Self)) {
        let parent = self.function_scope.replace(span.start);
        let changes = &mut self.syntax.function_scope_changes;
        changes.push((span.start, self.function_scope));
        visit(self);
        self.function_scope = parent;
        self.syntax.function_scope_changes.push((span.end, parent));
    }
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

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.visit_in_function_scope(function.span, |visitor| {
            walk::walk_function(visitor, function, flags);
        });
    }

    fn visit_arrow_function_expression(&mut self, function: &ArrowFunctionExpression<'a>) {
        self.visit_in_function_scope(function.span, |visitor| {
            walk::walk_arrow_function_expression(visitor, function);
        });
    }
}
