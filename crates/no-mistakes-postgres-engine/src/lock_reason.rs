use oxc_allocator::Vec as ArenaVec;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BlockStatement, CallExpression, CatchClause, Comment,
    Expression, Function, FunctionBody, Program, PropertyDefinition, Statement, SwitchCase,
    VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;
use oxc_syntax::scope::ScopeFlags;

mod ordering;
mod reach;
pub use ordering::OrderingStatement;

#[derive(Default)]
pub struct LockReasonSyntax {
    pub semicolons: Vec<u32>,
    pub declarations: crate::fx::FxHashMap<u32, u32>,
    pub call_ends: crate::fx::FxHashMap<u32, u32>,
    /// Statement and control-flow body ranges for ordering only.
    pub ordering_statements: Vec<OrderingStatement>,
    pub statements: Vec<(u32, u32)>,
    /// Rust block openings truncate header comment windows.
    pub block_opens: Vec<u32>,
    /// Non-last sibling expressions (Rust): a lock's comment window ends at its own sibling.
    pub siblings: Vec<crate::prepared::rust_sql::call_sites::Sibling>,
    pub arrow_parents: crate::fx::FxHashMap<u32, Option<u32>>,
    pub function_scope_changes: Vec<(u32, Option<u32>)>,
    /// Arrows that are the whole value of one statement, by scope start.
    pub sole_arrows: crate::fx::FxHashSet<u32>,
    /// `.append(..)` calls by end offset, as `(start, argument start)`.
    pub appends: crate::fx::FxHashMap<u32, (u32, u32)>,
    /// Literal tagged initializers of exported constants. The SQL projection
    /// must still prove that a lock came from this exact byte range.
    pub fragment_exports: Vec<(u32, u32)>,
    /// Declared names by start offset, with the span of a value that is text.
    pub declared_text: Vec<(u32, Option<(u32, u32)>)>,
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
            .ordering_statements
            .sort_by_key(OrderingStatement::sort_key);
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
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_statement(&mut self, statement: &Statement<'a>) {
        self.record_statement(statement);
        self.record_sole_value(statement);
        self.record_fragment_exports(statement);
        walk::walk_statement(self, statement);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.record_block(block);
        walk::walk_block_statement(self, block);
    }

    fn visit_switch_case(&mut self, case: &SwitchCase<'a>) {
        self.record_switch_case(case);
        walk::walk_switch_case(self, case);
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'a>) {
        self.record_catch_clause(clause);
        walk::walk_catch_clause(self, clause);
    }

    fn visit_property_definition(&mut self, field: &PropertyDefinition<'a>) {
        self.record_property(field);
        self.record_sole_arrows(field.value.as_ref());
        walk::walk_property_definition(self, field);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.syntax
            .call_ends
            .entry(call.span.start)
            .and_modify(|end| *end = (*end).max(call.span.end))
            .or_insert(call.span.end);
        self.record_append(call);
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
        self.record_declared_text(declaration);
        // Only a single binding and a direct concise chain identify one
        // owner. Never descend through a wrapper call into its callbacks.
        if let [binding] = declaration.declarations.as_slice() {
            self.record_sole_arrows(binding.init.as_ref());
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
