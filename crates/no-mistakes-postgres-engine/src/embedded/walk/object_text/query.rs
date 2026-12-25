//! Read the query of a call that passes an object or a choice.

use super::super::resolve::argument_call;
use super::super::ScopeVisitor;
use crate::embedded::helpers::sentinel::is_bare;
use crate::embedded::object_queries::{ObjectQuery, QueryArm};
use crate::embedded::{call_argument, unproven::text_of, EmbeddedSqlCall};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_allocator::Allocator;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast::builder::AstBuilder;
use oxc_span::GetSpan;

impl ScopeVisitor<'_> {
    /// Keep what is known of the query beside the shared call.
    pub(in crate::embedded::walk) fn record_query_text(
        &mut self,
        call: &CallExpression<'_>,
        recovered: &EmbeddedSqlCall,
        sql_index: usize,
    ) {
        self.note_object_query(call, sql_index);
        let Some(argument) = call_argument(call, sql_index) else {
            return;
        };
        let fragments = self.collect_call_fragments(call, recovered, argument);
        self.note_query_start(call, recovered, argument, !fragments.is_empty());
        if !fragments.is_empty() {
            let recorded = &mut self.call_fragment_state.call_fragments;
            recorded.insert((call.span.start, call.span.end), fragments);
        }
    }

    /// Read the query of `call` when it is an object or a choice.
    fn note_object_query(&mut self, call: &CallExpression<'_>, sql_index: usize) {
        if self.head_calls_only {
            return;
        }
        let Some(argument) = call_argument(call, sql_index) else {
            return;
        };
        let choice = match unwrap_ts_wrappers(argument) {
            Expression::ConditionalExpression(_) => true,
            Expression::ObjectExpression(_) => false,
            // The shared call has read a plain text already.
            _ if self.object_text(argument).is_none() => return,
            _ => false,
        };
        let mut query = ObjectQuery::default();
        self.read_arms(call, argument, &mut query);
        if !query.object {
            // A bare import says nothing yet.
            let known = |arm: &QueryArm| {
                let text = arm.call.sql_text.as_deref();
                text.is_some_and(|text| !is_bare(text)) || !arm.call.variants.is_empty()
            };
            query.arms.retain(known);
        }
        if query.object || (choice && !query.arms.is_empty()) {
            let span = (call.span.start, call.span.end);
            self.object_queries.insert(span, query);
        }
    }

    fn read_arms(&self, call: &CallExpression<'_>, arm: &Expression<'_>, query: &mut ObjectQuery) {
        match unwrap_ts_wrappers(arm) {
            Expression::ConditionalExpression(choice) => {
                self.read_arms(call, &choice.consequent, query);
                self.read_arms(call, &choice.alternate, query);
            }
            Expression::ObjectExpression(object) => {
                query.object = true;
                query.arms.push(self.read_arm(call, text_of(object)));
            }
            _ => match self.object_text(arm) {
                Some(name) => {
                    query.object = true;
                    query.named = true;
                    let allocator = Allocator::default();
                    let builder = AstBuilder::new(&allocator);
                    let name = allocator.alloc_str(&name);
                    let text = Expression::new_identifier(arm.span(), name, &builder);
                    query.arms.push(self.read_arm(call, Some(&text)));
                }
                None => query.arms.push(self.read_arm(call, Some(arm))),
            },
        }
    }

    fn read_arm(&self, call: &CallExpression<'_>, text: Option<&Expression<'_>>) -> QueryArm {
        let read = argument_call(self, call, String::new(), text);
        let fragments = text
            .map(|text| self.collect_call_fragments(call, &read, text))
            .unwrap_or_default();
        let starts = text
            .map(|text| self.starts_of(&read, text, !fragments.is_empty()))
            .unwrap_or_default();
        QueryArm {
            call: read,
            fragments,
            starts,
            lines: Vec::new(),
        }
    }
}
