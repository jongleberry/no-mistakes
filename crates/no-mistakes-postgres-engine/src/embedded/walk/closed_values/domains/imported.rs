//! Literal lists and string types a file takes from another module.
//!
//! The walk sees one file, so it records which imported names could be closed
//! sets. The request-wide projection resolves them and fills deferred templates.
use super::{Row, Rows, ScopeVisitor};
use crate::fx::FxHashMap;

use std::collections::BTreeMap;

mod exported;
pub(super) use exported::truthiness_key;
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
    /// A list read through a guarded `.find` or `tuple[position]`, whose members
    /// another module could change.
    Find,
    /// An exported `const` string interpolated into a derived const-array template.
    Const,
    /// An object of rows read by a key typed `keyof typeof catalog`.
    Catalog,
    /// Such a key. It is never requested: the catalog it names is.
    Key,
    /// One exported object, a row of a local list.
    Record,
    /// A named function returning a private catalog entry.
    Lookup,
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
    consts: FxHashMap<String, Vec<String>>,
    pub(super) finds: FxHashMap<String, Vec<BTreeMap<String, String>>>,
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
            ImportKind::Const => {
                self.consts.insert(request.local.clone(), values);
            }
            ImportKind::Catalog | ImportKind::Key | ImportKind::Lookup | ImportKind::Record => {}
            ImportKind::Find => {
                let rows = values
                    .into_iter()
                    .map(|value| BTreeMap::from([(String::new(), value)]))
                    .collect();
                self.finds.insert(request.local.clone(), rows);
            }
        }
    }

    pub fn insert_rows(&mut self, request: &ImportRequest, rows: Vec<BTreeMap<String, String>>) {
        self.finds.insert(request.local.clone(), rows);
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
            && self.queries.is_empty()
            && self.lists.is_empty()
            && self.consts.is_empty()
            && self.finds.is_empty()
    }

    pub(in crate::embedded::walk) fn get(
        &self,
        name: &str,
        kind: ImportKind,
    ) -> Option<&Vec<String>> {
        match kind {
            ImportKind::Type => &self.types,
            ImportKind::Query => &self.queries,
            ImportKind::Filter => &self.lists,
            ImportKind::Const => &self.consts,
            ImportKind::Find
            | ImportKind::Catalog
            | ImportKind::Key
            | ImportKind::Lookup
            | ImportKind::Record => return None,
        }
        .get(name)
    }
}
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_named_import(&mut self, name: &str) {
        let domains = &mut self.literal_objects.closed.domains;
        domains.import_names.insert(name.to_owned());
        domains.note_alias(
            name,
            Some(super::deferred::List::of(name, ImportKind::Type)),
        );
    }
}

impl ScopeVisitor<'_> {
    /// The rows `(typeof name)[number]` names when `name` is a local filtered list.
    pub(super) fn member_rows(&self, name: &str) -> Option<std::sync::Arc<Rows>> {
        if !matches!(self.domain_scope(name), None | Some(0)) {
            return None;
        }
        let domains = self.domains();
        let values = domains
            .filtered
            .get(name)
            .filter(|values| !values.is_empty())?;
        let items = values
            .iter()
            .map(|value| Row::from_iter([(String::new(), value.clone())]))
            .collect();
        Some(std::sync::Arc::new(Rows::plain(items, values.len())))
    }
}

mod requests;
pub(in crate::embedded) use requests::import_requests;
