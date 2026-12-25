//! Whether an append runs whenever its builder is declared.
use super::super::ScopeVisitor;
use oxc_ast::ast::{BindingPattern, VariableDeclarator};

impl ScopeVisitor<'_> {
    /// Keep how deep in branches and loops a builder is declared. The names of
    /// a block are bound before its statements are walked, so this is noted
    /// where the declaration itself is.
    pub(in crate::embedded::walk) fn note_builder_depth(
        &mut self,
        declarator: &VariableDeclarator<'_>,
    ) {
        let BindingPattern::BindingIdentifier(name) = &declarator.id else {
            return;
        };
        if !self.executor_options.track_composed_builders {
            return;
        }
        if let Some(key) = self.builder_key(name.name.as_str()) {
            let depth = (self.control_depth, self.loop_depth);
            self.builder_depths.insert(key, depth);
        }
    }

    /// Whether `name.append(..)` here may not run, or run more than once, for
    /// one run of the declaration. Only a query that tracks composed builders
    /// knows the depth of the declaration.
    pub(in crate::embedded::walk) fn append_may_not_run(&self, name: &str) -> bool {
        let declared = (self.builder_key(name))
            .and_then(|key| self.builder_depths.get(&key).copied())
            .unwrap_or_default();
        (self.control_depth, self.loop_depth) != declared || self.append_crosses_function(name)
    }

    pub(super) fn builder_key(&self, name: &str) -> Option<(usize, String)> {
        let scope = (self.scopes.iter()).rposition(|scope| scope.contains_key(name))?;
        Some((scope, name.to_string()))
    }
}
