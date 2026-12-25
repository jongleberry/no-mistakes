//! `{ ...options, notify: false }`, a copy of an options object that keeps its
//! transaction.

use super::state::Captured;
use super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectPropertyKind, VariableDeclarator};
use oxc_ast_visit::walk;

/// The transaction an object literal copies from the one options object it
/// spreads. An executor property of its own, a second spread or a key that
/// cannot be read could replace it, so any of them gives `None`.
pub(super) fn copied(visitor: &ScopeVisitor<'_>, expression: &Expression<'_>) -> Option<Captured> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    let mut copied = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) if copied.is_none() => {
                let Expression::Identifier(id) = unwrap_ts_wrappers(&spread.argument) else {
                    return None;
                };
                copied = Some(super::captured_option(visitor, id)?);
            }
            ObjectPropertyKind::ObjectProperty(property) if !property.key.is_computed() => {
                let name = static_property_key_name(&property.key)?;
                let executors = &visitor.executor_options.executor_option_properties;
                if executors.iter().any(|executor| *executor == name) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    copied
}

impl<'a> ScopeVisitor<'a> {
    /// Walk a declaration, and return what `const quiet = { ...options }` copies.
    /// The copy is read first: to the walk, any other use of `options` ends what
    /// is known of it.
    pub(in crate::embedded::walk) fn walk_copied_options(
        &mut self,
        declaration: &VariableDeclarator<'a>,
    ) -> Option<Captured> {
        let copied = declaration
            .init
            .as_ref()
            .filter(|_| self.declaring_const)
            .and_then(|init| copied(self, init));
        walk::walk_variable_declarator(self, declaration);
        copied
    }
}
