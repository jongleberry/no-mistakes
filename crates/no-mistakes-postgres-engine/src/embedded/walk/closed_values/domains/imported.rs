//! Literal lists and string types a file takes from another module.
//!
//! The walk sees one file, so it records which imported names could be closed
//! sets. The request-wide projection resolves them and walks the file again.
use super::{Row, Rows, ScopeVisitor};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::derived_arrays::{Val, Vals};
use std::collections::BTreeMap;
mod exported;
pub use exported::{ExportedLiterals, ModuleLiterals};

/// How the importer uses a name, which decides what proves its members.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportKind {
    /// A type annotation: a static fact.
    Type,
    /// `typeof list` in a type: a static fact.
    Query,
    /// A list filtered at runtime, whose members another module could change.
    Filter,
    /// A list queried through a guarded `.find`, whose members another module could change.
    Find,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImportRequest {
    pub specifier: String,
    pub imported: String,
    pub local: String,
    pub kind: ImportKind,
}

/// The members proven for each local import name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportedLiterals {
    types: FxHashMap<String, Vec<String>>,
    queries: FxHashMap<String, Vec<String>>,
    lists: FxHashMap<String, Vec<String>>,
    finds: FxHashMap<String, Vec<BTreeMap<String, String>>>,
    find_strings: FxHashSet<String>,
}

impl ImportedLiterals {
    pub fn insert(&mut self, request: &ImportRequest, values: Vec<String>) {
        match request.kind {
            ImportKind::Type => {
                self.types.insert(request.local.clone(), values);
            }
            ImportKind::Query => {
                self.queries.insert(request.local.clone(), values);
            }
            ImportKind::Filter => {
                self.lists.insert(request.local.clone(), values);
            }
            ImportKind::Find => {
                let rows = values
                    .into_iter()
                    .map(|value| BTreeMap::from([(String::new(), value)]))
                    .collect();
                self.finds.insert(request.local.clone(), rows);
                self.find_strings.insert(request.local.clone());
            }
        }
    }

    pub fn insert_rows(&mut self, request: &ImportRequest, rows: Vec<BTreeMap<String, String>>) {
        self.finds.insert(request.local.clone(), rows);
        self.find_strings.remove(&request.local);
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
            && self.queries.is_empty()
            && self.lists.is_empty()
            && self.finds.is_empty()
    }

    pub(super) fn has_lists(&self) -> bool {
        !self.lists.is_empty() || !self.finds.is_empty()
    }

    pub(super) fn string_names(&self) -> impl Iterator<Item = String> + '_ {
        self.lists.keys().chain(self.find_strings.iter()).cloned()
    }

    pub(super) fn find_rows(&self) -> impl Iterator<Item = (&String, Rows)> {
        self.finds.iter().map(|(name, rows)| {
            let items = rows
                .iter()
                .map(|row| row.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .collect();
            (
                name,
                Rows {
                    count: rows.len(),
                    items,
                },
            )
        })
    }

    pub(super) fn list_values(&self) -> Vals {
        let mut vals: Vals = self
            .lists
            .iter()
            .map(|(name, values)| (name.clone(), values.iter().cloned().map(Val::Str).collect()))
            .collect();
        for (name, rows) in &self.finds {
            let values = if self.find_strings.contains(name) {
                rows.iter()
                    .filter_map(|row| row.get("").cloned().map(Val::Str))
                    .collect()
            } else {
                rows.iter()
                    .map(|row| {
                        Val::Obj(
                            row.iter()
                                .map(|(k, v)| (k.clone(), Val::Str(v.clone())))
                                .collect(),
                        )
                    })
                    .collect()
            };
            vals.insert(name.clone(), values);
        }
        vals
    }
}

impl ScopeVisitor<'_> {
    /// Replace the unknown an import binds with the members proven for it.
    pub(in crate::embedded::walk) fn apply_imported_literals(&mut self, name: &str) {
        let closed = &mut self.literal_objects.closed;
        if let (Some(values), Some(frame)) = (
            closed.domains.imported.types.get(name),
            closed.relation_type_frames.last_mut(),
        ) {
            frame.insert(name.to_owned(), values.clone());
        }
        if let (Some(values), Some(frame)) = (
            closed.domains.imported.queries.get(name),
            closed.const_literal_arrays.last_mut(),
        ) {
            frame.insert(name.to_owned(), values.clone());
        }
    }

    /// The rows `(typeof name)[number]` names when `name` is a filtered list or
    /// an imported tuple. Both hold only strings, at module scope.
    pub(super) fn member_rows(&self, name: &str) -> Option<std::sync::Arc<Rows>> {
        if !matches!(self.domain_scope(name), None | Some(0)) {
            return None;
        }
        let domains = self.domains();
        let values = domains
            .filtered
            .get(name)
            .or_else(|| domains.imported.queries.get(name))
            .filter(|values| !values.is_empty())?;
        let items = values
            .iter()
            .map(|value| Row::from_iter([(String::new(), value.clone())]))
            .collect();
        Some(std::sync::Arc::new(Rows {
            items,
            count: values.len(),
        }))
    }
}

#[path = "imported/requests.rs"]
mod requests;
pub(in crate::embedded) use requests::import_requests;
