use super::super::super::placeholders::{count_placeholders, renumber_placeholders};
use super::super::super::{EmbeddedSqlCall, EmbeddedSqlKind};
use super::compose::static_fragment;
use super::functions::provenance::RecoveredSql;
use super::ScopeVisitor;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use std::cell::RefCell;
use std::num::NonZeroU32;

pub(in crate::embedded) mod positions;

pub(crate) fn apply_append(visitor: &mut ScopeVisitor<'_>, call: &CallExpression<'_>) {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return;
    };
    if member.property.name != "append" {
        return;
    }
    let Expression::Identifier(ident) = unwrap_ts_wrappers(&member.object) else {
        return;
    };
    apply_append_to(visitor, ident.name.as_str(), call);
}

/// Appends `call`'s argument to the builder `name`; `call` is one `.append`
/// link, whose receiver may be an earlier link of the same fluent chain.
pub(crate) fn apply_append_to(
    visitor: &mut ScopeVisitor<'_>,
    name: &str,
    call: &CallExpression<'_>,
) {
    visitor.output_link(name, call);
    if visitor.join_unread_append(name, call) {
        return;
    }
    let Some(arg) = first_static_arg(call, visitor) else {
        if let Some(id) = visitor.binding(name).and_then(|b| b.builder_identity) {
            if let Some(input) = call
                .arguments
                .first()
                .and_then(|a| a.as_expression())
                .and_then(|arg| EmbeddedSqlCall::input_name(arg, visitor.source))
            {
                visitor.unread_appends.builders.entry(id).or_insert(input);
            }
        }
        visitor.mark_dynamic_keep_known_statement(name);
        return;
    };
    // Loops may append a runtime-unknown number of times. Nested functions
    // that mutate an outer binding are walked even when they never run.
    // Sequential function-local mutations still compose. Conditional static
    // fragments keep recovered SQL but mark Dynamic so INSERT cannot pass
    // a branch-only ORDER BY as if it always ran.
    if visitor.append_may_not_run(name) {
        if !visitor.adjacent_append(call) {
            visitor.mark_dynamic_keep_known_statement(name);
            return;
        }
        visitor
            .imported_sites
            .borrow_mut()
            .note_guarded_append(&arg);
    }
    let offset = visitor
        .lookup(name)
        .and_then(|binding| binding.sql)
        .map(|sql| count_placeholders(&sql))
        .unwrap_or_default();
    let (fragment_line, fragment_positions) = positions::fragment(call, visitor, offset, &arg);
    for scope in visitor.scopes.iter_mut().rev() {
        if let Some(binding) = scope.get_mut(name) {
            match (&binding.sql, binding.kind) {
                (Some(sql), EmbeddedSqlKind::ImmutableLocal | EmbeddedSqlKind::Composed) => {
                    positions::append(
                        &mut binding.sql_source_positions,
                        sql,
                        binding.line,
                        fragment_line,
                        &fragment_positions,
                    );
                    let arg = renumber_placeholders(&arg, count_placeholders(sql));
                    binding.sql = Some(format!("{sql}{arg}"));
                    binding.kind = EmbeddedSqlKind::Composed;
                }
                _ => {
                    super::super::scope::mark_binding_dynamic_keep_known_statement(binding);
                }
            }
            break;
        }
    }
    visitor.note_composed_builder(name);
}

/// Appends an imported builder helper's text to `name`, as `name.append(text)`
/// would: straight-line code composes, anything conditional keeps only the
/// verified leading statement.
pub(crate) fn apply_hole_append(visitor: &mut ScopeVisitor<'_>, name: &str, hole: &RecoveredSql) {
    if visitor.append_may_not_run(name) {
        visitor.mark_dynamic_keep_known_statement(name);
        return;
    }
    for scope in visitor.scopes.iter_mut().rev() {
        if let Some(binding) = scope.get_mut(name) {
            match (&binding.sql, binding.kind) {
                (Some(sql), EmbeddedSqlKind::ImmutableLocal | EmbeddedSqlKind::Composed) => {
                    positions::append(
                        &mut binding.sql_source_positions,
                        sql,
                        binding.line,
                        hole.line,
                        &hole.positions,
                    );
                    binding.sql = Some(format!("{sql}{}", hole.sql));
                    binding.kind = EmbeddedSqlKind::Composed;
                }
                _ => super::super::scope::mark_binding_dynamic_keep_known_statement(binding),
            }
            break;
        }
    }
    visitor.note_composed_builder(name);
}

pub(in crate::embedded::walk) fn first_static_arg(
    call: &CallExpression<'_>,
    visitor: &ScopeVisitor<'_>,
) -> Option<String> {
    let expression = call.arguments.first()?.as_expression()?;
    // `.append(fragment)` copies a tagged const's SQL. An untagged template
    // would stringify that object, so that path stays in `static_fragment`.
    if let Expression::Identifier(ident) = unwrap_ts_wrappers(expression) {
        return super::super::imported::constants::appended_identifier(visitor, ident);
    }
    if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(expression) {
        if let Some(hole) =
            super::super::imported::constants::namespace::piece(visitor, member, true)
        {
            return Some(hole);
        }
    }
    static_fragment(expression, visitor)
}

/// Names for diagnostics only. Neither map participates in SQL recovery.
#[derive(Default)]
pub(in crate::embedded::walk) struct UnreadAppends {
    builders: FxHashMap<NonZeroU32, Box<str>>,
    chains: RefCell<FxHashMap<(u32, u32), Box<str>>>,
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn unread_link(
        &self,
        chain: &CallExpression<'_>,
        arg: &Expression<'_>,
    ) {
        if let Some(name) = EmbeddedSqlCall::input_name(arg, self.source) {
            self.unread_appends
                .chains
                .borrow_mut()
                .entry((chain.span.start, chain.span.end))
                .or_insert(name);
        }
    }

    pub(super) fn describe_input(&self, result: &mut EmbeddedSqlCall, arg: &Expression<'_>) {
        let input = match unwrap_ts_wrappers(arg) {
            Expression::Identifier(id) => self
                .binding(id.name.as_str())
                .and_then(|b| b.builder_identity)
                .and_then(|id| self.unread_appends.builders.get(&id).cloned()),
            Expression::CallExpression(call) => self
                .unread_appends
                .chains
                .borrow()
                .get(&(call.span.start, call.span.end))
                .cloned(),
            _ => None,
        };
        if input.is_some() {
            result.unresolved_input = input;
        }
        result.note_input(arg, self.source);
    }
}
