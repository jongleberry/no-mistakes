//! `const row = catalog[key]` over an imported catalog. Its fields share the
//! binding, so paired columns cannot cross rows.
use super::deferred::List;
use super::imported::ImportKind;
use super::pending_find::Find;
use super::{BindingIdentifier, Expression, ScopeVisitor};
use oxc_ast::ast::ComputedMemberExpression;

impl ScopeVisitor<'_> {
    /// `const row = catalog[key]` over an imported catalog, where `key` is
    /// typed as a key of that same catalog.
    pub(super) fn defer_keyed(
        &mut self,
        id: &BindingIdentifier<'_>,
        member: &ComputedMemberExpression<'_>,
    ) {
        let (Expression::Identifier(catalog), Expression::Identifier(key)) =
            (&member.object, &member.expression)
        else {
            return;
        };
        let name = catalog.name.as_str();
        if member.optional || self.domain_scope(name).is_some_and(|scope| scope != 0) {
            return;
        }
        let keyed_by_catalog = self
            .domain_scope(key.name.as_str())
            .and_then(|scope| self.domains().deferred.bindings.get(scope))
            .and_then(|frame| frame.get(key.name.as_str()))
            .is_some_and(|(_, list)| list.kind == ImportKind::Key && list.name == name);
        if !keyed_by_catalog {
            return;
        }
        let list = List {
            name: name.to_owned(),
            kind: ImportKind::Catalog,
            guards: vec![],
            predicates: vec![],
            find: Some(Find::keyed()),
        };
        if let Some(frame) = self
            .literal_objects
            .closed
            .domains
            .deferred
            .bindings
            .last_mut()
        {
            frame.insert(id.name.to_string(), (id.span.start, list));
        }
    }

    /// The deferred list behind a module-scope imported name.
    pub(in crate::embedded::walk) fn imported_list(&self, name: &str) -> Option<List> {
        if self.domain_scope(name).is_some_and(|scope| scope != 0)
            || !self.domains().import_names.contains(name)
        {
            return None;
        }
        Some(List {
            name: name.to_owned(),
            kind: ImportKind::Filter,
            guards: vec![],
            predicates: vec![],
            find: None,
        })
    }
}
