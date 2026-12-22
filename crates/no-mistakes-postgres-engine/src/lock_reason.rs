use oxc_allocator::Vec as ArenaVec;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, CallExpression, Comment, Expression, Function, FunctionBody,
    Program, Statement, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
use oxc_syntax::identifier::is_white_space;
use oxc_syntax::scope::ScopeFlags;

#[derive(Default)]
pub struct LockReasonSyntax {
    pub semicolons: Vec<u32>,
    pub declarations: crate::fx::FxHashMap<u32, u32>,
    pub call_ends: crate::fx::FxHashMap<u32, u32>,
    /// TS statement ranges for ordering only.
    pub ordering_statements: Vec<(u32, u32)>,
    pub statements: Vec<(u32, u32)>,
    /// Rust block openings truncate header comment windows.
    pub block_opens: Vec<u32>,
    /// Non-last sibling expressions (Rust): a lock's comment window ends at its own sibling.
    pub siblings: Vec<crate::prepared::rust_sql::call_sites::Sibling>,
    pub arrow_parents: crate::fx::FxHashMap<u32, Option<u32>>,
    pub function_scope_changes: Vec<(u32, Option<u32>)>,
}

impl LockReasonSyntax {
    pub fn collect(source: &str, program: &Program<'_>) -> Self {
        let mut visitor = Collector {
            source,
            comments: &program.comments,
            syntax: Self::default(),
            function_scope: None,
            inside_argument: false,
            argument_expression: false,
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
    function_scope: Option<u32>,
    inside_argument: bool,
    argument_expression: bool,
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
        let parent = self.function_scope.replace(span.start);
        let changes = &mut self.syntax.function_scope_changes;
        changes.push((span.start, self.function_scope));
        visit(self);
        self.function_scope = parent;
        self.syntax.function_scope_changes.push((span.end, parent));
    }

    fn leading_comment_start(&self, mut start: u32) -> u32 {
        // Only trivia may separate a reason from the arrow it introduces.
        // In particular a return expression or another array item stops us.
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
            // Oxc marks only the first comment after a newline. Keep walking
            // across adjacent comments, but leave earlier trailing groups alone.
            inline &= !gap.contains('\n');
            start = comment.span.start;
            if inline || comment.preceded_by_newline() {
                leading = start;
            }
        }
        leading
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
        let Span { start, end, .. } = statement.span();
        let semi = end > start && self.source.as_bytes()[end as usize - 1] == b';';
        if semi {
            self.syntax.semicolons.push(end - 1);
        }
        self.syntax
            .ordering_statements
            .push((start, end - u32::from(semi)));
        walk::walk_statement(self, statement);
    }

    fn visit_property_definition(&mut self, field: &oxc_ast::ast::PropertyDefinition<'a>) {
        self.syntax
            .ordering_statements
            .push((field.span.start, field.span.end));
        walk::walk_property_definition(self, field);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.syntax
            .call_ends
            .entry(call.span.start)
            .and_modify(|end| *end = (*end).max(call.span.end))
            .or_insert(call.span.end);
        walk::walk_call_expression(self, call);
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        // A callback still isolates its own locks, but declarations in its
        // block belong to that block, independent of the surrounding call.
        let previous = std::mem::take(&mut self.argument_expression);
        walk::walk_function_body(self, body);
        self.argument_expression = previous;
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        // Only a single binding and a direct concise chain identify one
        // owner. Never descend through a wrapper call into its callbacks.
        if let [binding] = declaration.declarations.as_slice() {
            let mut expression = binding.init.as_ref().map(Expression::without_parentheses);
            while let Some(Expression::ArrowFunctionExpression(arrow)) = expression {
                expression = arrow.get_expression().map(Expression::without_parentheses);
                if let Some(Expression::CallExpression(call)) = expression {
                    self.syntax
                        .declarations
                        .insert(call.span.start, declaration.span.start);
                }
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_arguments(&mut self, arguments: &ArenaVec<'a, Argument<'a>>) {
        let inside_argument = std::mem::replace(&mut self.inside_argument, true);
        let expression = std::mem::replace(&mut self.argument_expression, true);
        walk::walk_arguments(self, arguments);
        self.argument_expression = expression;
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
        let mut span = function.span;
        if !self.argument_expression {
            span.start = self.leading_comment_start(span.start);
            self.syntax
                .arrow_parents
                .insert(span.start, self.function_scope);
        }
        self.visit_in_function_scope(span, function.body.is_expression(), |visitor| {
            walk::walk_arrow_function_expression(visitor, function);
        });
    }
}
