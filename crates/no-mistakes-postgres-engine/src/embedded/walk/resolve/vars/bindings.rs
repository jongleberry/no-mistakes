//! Which scope a `var` name belongs to, and what a binding forgets when a
//! write makes its SQL unknown.

use super::super::super::super::EmbeddedSqlKind;
use super::{for_each_bound_name, BindingState, ScopeVisitor};
use oxc_ast::ast::BindingPattern;

pub(in crate::embedded::walk::resolve) fn invalidate_vars(
    pattern: &BindingPattern<'_>,
    visitor: &mut ScopeVisitor<'_>,
) {
    for_each_bound_name(pattern, &mut |name| {
        let index = var_scope(visitor, name);
        if let Some(binding) = visitor.scopes[index].get_mut(name) {
            clear_binding(binding);
        }
        visitor.clear_builder_fragment(index, name);
    });
}

pub(super) fn var_scope(visitor: &ScopeVisitor<'_>, name: &str) -> usize {
    let owner = visitor.var_scopes.last().copied().unwrap_or(0);
    // A simple catch parameter may legally share a hoisted var name. Its
    // initializer assigns the catch binding, leaving the outer var alone.
    (owner..visitor.scopes.len())
        .rev()
        .find(|&index| visitor.scopes[index].contains_key(name))
        .unwrap_or(owner)
}

pub(super) fn clear_binding(binding: &mut BindingState) {
    binding.output = None;
    binding.value_identity = None;
    binding.executor_alias = None;
    binding.initialized = true;
    binding.sql = None;
    binding.sql_builder = false;
    binding.sql_source_positions.clear();
    binding.condition_key = None;
    binding.variants = None;
    binding.builder_identity = None;
    binding.kind = EmbeddedSqlKind::Dynamic;
}
