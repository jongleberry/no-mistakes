use super::{scope, BindingState, ScopeVisitor};
use oxc_ast::ast::{ReturnStatement, TryStatement};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashMap;

impl ScopeVisitor<'_> {
    pub(super) fn invalidate_exited_execution(&mut self) {
        let owner = self
            .member_query_proof
            .function_ids
            .last()
            .copied()
            .unwrap_or(0);
        self.exited_functions.insert(owner);
        self.invalidate_execution_variants();
    }

    pub(super) fn invalidate_execution_variants(&mut self) {
        let owner = self.function_scopes.last().copied().unwrap_or(0);
        for scope in &mut self.scopes[owner..] {
            for binding in scope.values_mut() {
                binding.variants = None;
            }
        }
    }
}

pub(super) fn try_statement<'a>(visitor: &mut ScopeVisitor<'a>, statement: &TryStatement<'a>) {
    if visitor.executor_options.track_transaction_helpers {
        visitor.transaction_options.suspended += 1;
    }

    let mut before = visitor.scopes.clone();
    visitor.try_leaving_given.push(Vec::new());
    if statement.handler.is_some() {
        let outer_try = visitor
            .caught_try
            .replace((statement.block.span.start, visitor.control_depth));
        visitor.begin_output_try();
        visitor.with_caught_effects(|visitor| visitor.visit_block_statement(&statement.block));
        visitor.caught_try = outer_try;
    } else {
        visitor.visit_block_statement(&statement.block);
    }
    let try_leaving = visitor.take_try_leaving_given();
    visitor.propagate_try_leaving(&try_leaving, statement.handler.is_some());
    invalidate_exception_state(visitor, &before);
    let after_try_normal = visitor.given_texts();
    let mut after_given = after_try_normal.clone();
    let mut catch_leaving = Vec::new();
    if let Some(handler) = &statement.handler {
        visitor.join_try_leaving_where(&try_leaving, |exits| exits.throw);
        let after_try_throwing = visitor.given_texts();
        visitor.join_try_leaving_where(&try_leaving, |exits| !exits.throw);
        let catch_in = visitor.given_texts();
        before = visitor.scopes.clone();
        visitor.try_leaving_given.push(Vec::new());
        let normal = visitor.output_snapshot();
        visitor.enter_output_catch();
        visitor.visit_catch_clause(handler);
        visitor.join_outputs(&normal, &visitor.output_snapshot());
        catch_leaving = visitor.take_try_leaving_given();
        visitor.propagate_try_leaving(&catch_leaving, false);
        invalidate_exception_state(visitor, &before);
        let catch_out = visitor.given_texts();
        if let Some(exits) =
            super::variants::control::block_given_exits(&handler.body, visitor.break_ends_loop)
        {
            let for_outer = visitor.apply_phase_delta(&after_try_throwing, &catch_in, &catch_out);
            visitor.push_outer_try_leaving(&for_outer, exits);
            after_given = visitor.after_exiting_catch(
                &after_try_normal,
                &after_try_throwing,
                &catch_in,
                &catch_out,
                exits,
            );
        } else {
            after_given = visitor.apply_phase_delta(&after_try_throwing, &catch_in, &catch_out);
        }
    } else {
        visitor.join_try_leaving_where(&try_leaving, |_| true);
    }
    if let Some(finalizer) = &statement.finalizer {
        visitor.join_try_leaving_where(&catch_leaving, |_| true);
        let finally_in = visitor.given_texts();
        before = visitor.scopes.clone();
        visitor.try_leaving_given.push(Vec::new());
        visitor.visit_block_statement(finalizer);
        let finally_leaving = visitor.take_try_leaving_given();
        visitor.propagate_try_leaving(&finally_leaving, false);
        invalidate_exception_state(visitor, &before);
        let finally_out = visitor.given_texts();
        if let Some(exits) =
            super::variants::control::block_given_exits(finalizer, visitor.break_ends_loop)
        {
            visitor.push_outer_try_leaving(&finally_out, exits);
        }
        visitor.restore_after_finally(&after_given, &finally_in, &finally_out);
    } else {
        visitor.restore_given(&after_given);
    }
    if visitor.executor_options.track_transaction_helpers {
        visitor.transaction_options.suspended -= 1;
    }
}

fn invalidate_exception_state(
    visitor: &mut ScopeVisitor<'_>,
    before: &[HashMap<String, BindingState>],
) {
    let owner = visitor.function_scopes.last().copied().unwrap_or(0);
    for (index, bindings) in visitor.scopes.iter_mut().enumerate().skip(owner) {
        for (name, binding) in bindings {
            let old = before.get(index).and_then(|scope| scope.get(name));
            let changed = old.is_none_or(|old| {
                (
                    &old.sql,
                    old.kind,
                    old.builder_identity,
                    &old.variants,
                    old.builder_effect_revision,
                ) != (
                    &binding.sql,
                    binding.kind,
                    binding.builder_identity,
                    &binding.variants,
                    binding.builder_effect_revision,
                )
            });
            // A handler can see any earlier point in the preceding phase,
            // including the value before its last successful mutation.
            if changed {
                let preserved = old.is_some_and(|old| {
                    let mut sites = visitor.imported_sites.borrow_mut();
                    ScopeVisitor::join_exception_given(&mut sites, old, binding)
                });
                if !preserved {
                    scope::mark_binding_dynamic_keep_known_statement(binding);
                }
            }
            binding.variants = None;
        }
    }
}
pub(super) fn returned<'a>(visitor: &mut ScopeVisitor<'a>, statement: &ReturnStatement<'a>) {
    if let Some(argument) = &statement.argument {
        visitor.capture_projected_builder(argument);
        visitor.return_output(argument);
        visitor.note_returned_callback_call(argument);
        // A returned executor can be mutated outside this lexical scope.
        visitor.revoke_query_receiver(argument);
        visitor.note_returned_builder_fragments(argument);
    }
    // Returning a builder is treated as an escape below; an IIFE's result
    // needs the state it had just before that.
    visitor.capture_iife(statement);
    let suppress = visitor.consume_return(statement);
    if suppress {
        visitor.suppress_nested_builder_fragments += 1;
    }
    walk::walk_return_statement(visitor, statement);
    if suppress {
        visitor.suppress_nested_builder_fragments -= 1;
    }
    visitor.invalidate_exited_execution();
}
