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
            find: Some(Find::keyed(0..u32::MAX)),
            ..List::of(name, ImportKind::Catalog)
        };
        self.defer_row(id, list);
    }

    /// Records `id` as one row of a list that waits for an import.
    pub(super) fn defer_row(&mut self, id: &BindingIdentifier<'_>, list: List) {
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
        Some(List::of(name, ImportKind::Filter))
    }
}

impl ScopeVisitor<'_> {
    pub(super) fn bind_lookup(
        &mut self,
        pattern: &oxc_ast::ast::ObjectPattern<'_>,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) {
        let Expression::Identifier(name) = &call.callee else {
            return;
        };
        let [arg] = call.arguments.as_slice() else {
            return;
        };
        if !self.declaring_const
            || pattern.rest.is_some()
            || call.optional
            || self.imported_list(&name.name).is_none()
        {
            return;
        }
        let Some(keys) = arg
            .as_expression()
            .and_then(|expr| self.domain_column(expr))
        else {
            return;
        };
        if keys.values.is_empty() || keys.values.len() != keys.count {
            return;
        }
        for prop in &pattern.properties {
            let super::BindingPattern::BindingIdentifier(id) = &prop.value else {
                continue;
            };
            let Some(field) =
                super::cooked_property_key_name(&prop.key).filter(|_| !prop.key.is_computed())
            else {
                continue;
            };
            let mut find = Find::keyed(0..u32::MAX);
            find.keys = Some(keys.values.clone());
            find.projection = field.to_string();
            let list = List {
                find: Some(find),
                ..List::of(&name.name, ImportKind::Lookup)
            };
            if let Some(frame) = self
                .literal_objects
                .closed
                .domains
                .deferred
                .bindings
                .last_mut()
            {
                frame.insert(id.name.to_string(), (keys.id, list));
            }
        }
    }
}
pub(super) fn project(
    rows: &[std::collections::BTreeMap<String, String>],
    find: &Find,
) -> Option<Vec<String>> {
    find.keys
        .as_ref()?
        .iter()
        .map(|key| {
            let row = rows.iter().find(|row| row.get("") == Some(key))?;
            row.get(&find.projection).cloned()
        })
        .collect()
}
