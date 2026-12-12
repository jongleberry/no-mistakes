use oxc_allocator::Vec as ArenaVec;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, CallExpression, Comment, Function, Program, Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::identifier::is_white_space;
use oxc_syntax::scope::ScopeFlags;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LockReasonScope {
    Callback(u32),
    StandaloneArrow(u32),
}

#[derive(Default)]
pub(crate) struct LockReasonSyntax {
    pub(crate) semicolons: Vec<u32>,
    pub(crate) call_ends: crate::fx::FxHashMap<u32, u32>,
    pub(crate) function_scope_changes: Vec<(u32, Option<LockReasonScope>)>,
}

impl LockReasonSyntax {
    pub(crate) fn collect(source: &str, program: &Program<'_>) -> Self {
        let mut visitor = Collector {
            source,
            comments: &program.comments,
            syntax: Self::default(),
            function_scope: None,
            inside_argument: false,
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
    source: &'s str,
    comments: &'s [Comment],
    syntax: LockReasonSyntax,
    function_scope: Option<LockReasonScope>,
    inside_argument: bool,
}

impl Collector<'_> {
    fn visit_in_function_scope(
        &mut self,
        mut span: Span,
        concise: bool,
        visit: impl FnOnce(&mut Self),
    ) {
        if concise {
            span.end = self.trailing_comment_end(span.end);
        }
        let scope = if self.inside_argument {
            LockReasonScope::Callback(span.start)
        } else {
            LockReasonScope::StandaloneArrow(span.start)
        };
        let parent = self.function_scope.replace(scope);
        let changes = &mut self.syntax.function_scope_changes;
        changes.push((span.start, self.function_scope));
        visit(self);
        self.function_scope = parent;
        self.syntax.function_scope_changes.push((span.end, parent));
    }

    fn trailing_comment_end(&self, mut end: u32) -> u32 {
        // A concise body ends before its trailing trivia. A delimiter in the gap
        // ends the search so that a comment on a later argument stays outside.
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
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if let Some(end) = statement.span().end.checked_sub(1) {
            if self.source.as_bytes().get(end as usize) == Some(&b';') {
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

    fn visit_arguments(&mut self, arguments: &ArenaVec<'a, Argument<'a>>) {
        let inside_argument = std::mem::replace(&mut self.inside_argument, true);
        walk::walk_arguments(self, arguments);
        self.inside_argument = inside_argument;
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        if !self.inside_argument {
            walk::walk_function(self, function, flags);
            return;
        }
        self.visit_in_function_scope(function.span, false, |visitor| {
            walk::walk_function(visitor, function, flags);
        });
    }

    fn visit_arrow_function_expression(&mut self, function: &ArrowFunctionExpression<'a>) {
        self.visit_in_function_scope(function.span, function.body.is_expression(), |visitor| {
            walk::walk_arrow_function_expression(visitor, function);
        });
    }
}
