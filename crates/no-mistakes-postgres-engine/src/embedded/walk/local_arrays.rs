//! What the scopes of a module prove about arrays declared inside a function:
//! which are plain lists of SQL text, and which holes print a whole number.
use super::variants::template::append::receiver;
use crate::embedded::{
    first_call_argument, helpers::program::Lists, unproven::text_of, QueryStart,
};
use crate::explain_write_rollback::embedded::handle_syntax;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Program};
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast::AstKind;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, Span};
use std::sync::Arc;

mod batch;
mod bind_lists;
mod guard;
mod length;
mod lists;
mod numbers;
mod rows;

#[derive(Clone, Default)]
pub(super) struct LocalArrays {
    /// The separator every `join` of a list uses, by the span of the list's
    /// declared name and of each call that pushes to it.
    separators: FxHashMap<Span, String>,
    joins: FxHashSet<Span>,
    pub(super) single_ctes: FxHashSet<Span>,
    pub(super) row_prefixes: FxHashSet<Span>,
    pub(super) nonempty_joins: FxHashSet<Span>,
    /// Reads of the `length` of a list.
    lengths: FxHashSet<Span>,
    numbers: FxHashSet<Span>,
    pub(super) lists: Lists,
    pub(super) bind_joins: FxHashMap<Span, String>,
    /// References to a const string initialized with a proven batch template.
    bind_texts: FxHashMap<Span, Arc<QueryStart>>,
    projections: FxHashSet<Span>,
}

impl LocalArrays {
    pub(super) fn collect(program: &Program<'_>, source: &str, head_calls_only: bool) -> Self {
        let mut found = Self::default();
        // Scopes cost a walk, and most modules with SQL have neither form.
        if head_calls_only || !(source.contains(".join") || source.contains("$${")) {
            return found;
        }
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        for node in semantic.nodes().iter() {
            match node.kind() {
                AstKind::CallExpression(call) => found.note_projection(call),
                AstKind::VariableDeclarator(declarator) => {
                    let BindingPattern::BindingIdentifier(name) = &declarator.id else {
                        continue;
                    };
                    if !handle_syntax::is_const(&semantic, node.id()) {
                        continue;
                    }
                    let template = declarator
                        .init
                        .as_ref()
                        .and_then(|init| found.values_template(init));
                    if let (Some(symbol), Some(start)) = (name.symbol_id.get(), template) {
                        let start = Arc::new(start);
                        for read in semantic.scoping().get_resolved_references(symbol) {
                            let span = semantic.nodes().kind(read.node_id()).span();
                            found.bind_texts.insert(span, Arc::clone(&start));
                        }
                    }
                    bind_lists::record(
                        &semantic,
                        node.id(),
                        declarator,
                        name,
                        &mut found.bind_joins,
                    );
                    rows::record(
                        &semantic,
                        node.id(),
                        declarator,
                        name,
                        &mut found.row_prefixes,
                    );
                    let Some(list) = lists::list(&semantic, node.id(), declarator, name) else {
                        continue;
                    };
                    found
                        .nonempty_joins
                        .extend(guard::proven(&semantic, node.id(), &list));
                    for span in list.pushes.into_iter().chain([name.span]) {
                        found.separators.insert(span, list.separator.clone());
                    }
                    found.joins.extend(list.joins);
                    found.lengths.extend(list.lengths);
                }
                AstKind::TemplateLiteral(template) => {
                    if batch::single_cte(&semantic, template).is_some() {
                        found.single_ctes.insert(template.span);
                    }
                    for (quasi, hole) in template.quasis.iter().zip(&template.expressions) {
                        if quasi.value.raw.ends_with('$') && numbers::whole(&semantic, hole, 8) {
                            found.numbers.insert(hole.span());
                        }
                    }
                }
                _ => {}
            }
        }
        found
    }

    pub(super) fn values_start(&self, argument: &Expression<'_>) -> Option<QueryStart> {
        let text = match unwrap_ts_wrappers(argument) {
            Expression::ObjectExpression(object) => unwrap_ts_wrappers(text_of(object)?),
            text => text,
        };
        match text {
            Expression::Identifier(id) => self.bind_texts.get(&id.span).map(Arc::as_ref).cloned(),
            _ => self.values_template(text),
        }
    }

    // A conditional append needs preceding helper text in every alternative.
    // Other calls use the prepared pass, which preserves exact helper evidence.
    fn note_projection(&mut self, call: &CallExpression<'_>) {
        if !matches!(
            first_call_argument(call).map(unwrap_ts_wrappers),
            Some(Expression::ConditionalExpression(_))
        ) {
            return;
        }
        let mut link = call;
        while let Some(Expression::CallExpression(inner)) = receiver(link).map(unwrap_ts_wrappers) {
            if receiver(inner).is_none() {
                break;
            }
            match first_call_argument(inner).map(unwrap_ts_wrappers) {
                Some(Expression::CallExpression(helper)) => {
                    self.projections.insert(helper.span);
                }
                // The earlier conditional covers the rest of this chain.
                Some(Expression::ConditionalExpression(_)) => break,
                _ => {}
            }
            link = inner;
        }
    }

    pub(super) fn projection_lists(&self, call: Span) -> Option<&Lists> {
        self.projections.contains(&call).then_some(&self.lists)
    }

    pub(super) fn separator(&self, span: Span) -> Option<&str> {
        self.separators.get(&span).map(String::as_str)
    }

    pub(super) fn is_join(&self, call: Span) -> bool {
        self.joins.contains(&call)
    }

    pub(super) fn is_number(&self, hole: Span) -> bool {
        self.numbers.contains(&hole)
    }
}
