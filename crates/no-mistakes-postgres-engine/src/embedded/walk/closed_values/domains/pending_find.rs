//! A guarded find selects rows before projecting a field. All fields of the
//! same result share the binding id, so paired columns cannot cross rows.
use super::imported::truthiness_key;
use super::{
    deferred::List, imported::ImportKind, BindingIdentifier, DomainGuard, Expression, ScopeVisitor,
    Statement,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) struct Find {
    predicates: Vec<super::filters::Predicate>,
    field: String,
    keys: Option<Vec<String>>,
    within: std::ops::Range<u32>,
    projection: String,
    /// `catalog[key]` or `tuple[position]`: every row answers, whatever its
    /// fields hold.
    keyed: bool,
}

impl Find {
    /// Every row of a catalog read by one of its own keys, or of a tuple read
    /// by a `number` position.
    pub(super) fn keyed(within: std::ops::Range<u32>) -> Self {
        Self {
            predicates: vec![],
            field: String::new(),
            keys: None,
            within,
            projection: String::new(),
            keyed: true,
        }
    }

    pub(super) fn resolve(
        &self,
        rows: &[BTreeMap<String, String>],
        guards: &[DomainGuard],
    ) -> Option<Vec<String>> {
        if self.keyed {
            return project(&rows.iter().collect::<Vec<_>>(), guards, &self.projection);
        }
        let mut seen = BTreeSet::new();
        let mut matches = Vec::new();
        for row in rows {
            let value = row.get(&self.field)?;
            // A field of a string item is not a known value.
            if row.contains_key("") && self.predicates.iter().any(|p| p.reads_field()) {
                return None;
            }
            let item = |field: &str| row_item(row, field);
            if !self
                .predicates
                .iter()
                .all(|predicate| predicate.keeps(&item))
            {
                continue;
            }
            if self.keys.as_ref().is_none_or(|keys| keys.contains(value)) && seen.insert(value) {
                matches.push(row);
            }
        }
        if matches.is_empty() {
            return None;
        }
        project(&matches, guards, &self.projection)
    }
}

/// What a filter reads from a row: a field's string or truthiness, or for `""`
/// the row itself.
fn row_item<'a>(row: &'a BTreeMap<String, String>, field: &str) -> Option<&'a str> {
    if field.is_empty() && !row.contains_key("") {
        return Some(super::filters::OBJECT);
    }
    let flag = || row.get(&truthiness_key(field));
    row.get(field).or_else(flag).map(String::as_str)
}

/// One field of each row the guards leave, or `None` when a row lacks it.
fn project(
    rows: &[&BTreeMap<String, String>],
    guards: &[DomainGuard],
    field: &str,
) -> Option<Vec<String>> {
    super::column::survivors(rows, |row| {
        guards.iter().all(|g| g.accepts(row.get(&g.key)))
    })
    .into_iter()
    .map(|row| row.get(field).cloned())
    .collect()
}

impl ScopeVisitor<'_> {
    // The use scan is skipped when the module has no local list, no filtered
    // root and no imported name.
    pub(in crate::embedded::walk) fn record_find_guards(&mut self, statements: &[Statement<'_>]) {
        let domains = &mut self.literal_objects.closed.domains;
        for pair in statements.windows(2) {
            if let Some((id, _, range)) = super::find::guard(&pair[0], &pair[1]) {
                domains.guards.insert(id, range);
            }
        }
    }

    pub(super) fn defer_loop(&mut self, id: &BindingIdentifier<'_>, name: &str) {
        let Some(list) = self.imported_list(name) else {
            return;
        };
        self.defer_row(id, list);
    }

    pub(super) fn defer_find(
        &mut self,
        id: &BindingIdentifier<'_>,
        name: &str,
        field: &str,
        keys: Option<Vec<String>>,
        within: std::ops::Range<u32>,
    ) {
        if self.domain_scope(name).is_some_and(|scope| scope != 0) {
            return;
        }
        let find = |predicates| {
            Some(Find {
                predicates,
                field: field.to_owned(),
                keys: keys.clone(),
                within: within.clone(),
                projection: String::new(),
                keyed: false,
            })
        };
        if let Some(records) = self.domains().record_lists.get(name) {
            let list = List {
                find: find(Vec::new()),
                records: records.clone(),
                ..List::of(name, ImportKind::Record)
            };
            return self.defer_row(id, list);
        }
        // Resolve the original import behind a filtered list, so the
        // project-wide mutation checks still apply.
        let filtered = self.domains().deferred.filtered.get(name);
        let source = filtered.map_or(name, |list| list.name.as_str());
        if !self.domains().import_names.contains(source) {
            return;
        }
        let list = List {
            find: find(filtered.map_or_else(Vec::new, |list| list.predicates.clone())),
            ..List::of(source, ImportKind::Find)
        };
        self.defer_row(id, list);
    }

    fn pending_projection<'a>(&self, expr: &'a Expression<'_>) -> Option<(u32, &List, &'a str)> {
        let (id, field, scope) = self.domain_subject(expr)?;
        let (binding, list) = self
            .domains()
            .deferred
            .bindings
            .get(scope)?
            .get(id.name.as_str())?;
        if list.kind == ImportKind::Key {
            return None;
        }
        match &list.find {
            Some(find) if !find.within.contains(&id.span.start) => return None,
            None if field.is_some() => return None,
            _ => {}
        }
        Some((*binding, list, field.unwrap_or("")))
    }

    pub(super) fn deferred_target(&self, expr: &Expression<'_>) -> Option<(u32, String)> {
        let (id, _, key) = self.pending_projection(expr)?;
        Some((id, key.to_owned()))
    }

    pub(in crate::embedded::walk) fn deferred_column(
        &self,
        expr: &Expression<'_>,
    ) -> Option<(u32, List)> {
        let (id, list, field) = self.pending_projection(expr)?;
        let mut column = list.clone();
        if let Some(find) = &mut column.find {
            find.projection = field.to_owned();
        }
        column.guards.extend(
            self.domains()
                .domain_guards
                .iter()
                .filter(|g| g.domain == id)
                .cloned(),
        );
        Some((id, column))
    }
}

#[cfg(test)]
mod tests;
