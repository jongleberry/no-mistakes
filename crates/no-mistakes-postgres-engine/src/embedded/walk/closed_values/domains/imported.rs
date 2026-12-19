//! Literal lists and string types a file takes from another module.
//!
//! The walk sees one file, so it records which imported names could be closed
//! sets. The request-wide projection resolves them and walks the file again.
use super::{Program, Row, Rows, ScopeVisitor, Statement};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::derived_arrays::{Val, Vals};
use oxc_ast::ast::{ImportDeclarationSpecifier, TSTypeName, TSTypeQueryExprName};
use oxc_ast_visit::{walk, Visit};
mod exported;
pub use exported::{exported_literals, ExportedLiterals};

/// How the importer uses a name, which decides what proves its members.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportKind {
    /// A type annotation: a static fact.
    Type,
    /// `typeof list` in a type: a static fact.
    Query,
    /// A list filtered at runtime, whose members another module could change.
    Filter,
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
}

impl ImportedLiterals {
    pub fn insert(&mut self, request: &ImportRequest, values: Vec<String>) {
        let names = match request.kind {
            ImportKind::Type => &mut self.types,
            ImportKind::Query => &mut self.queries,
            ImportKind::Filter => &mut self.lists,
        };
        names.insert(request.local.clone(), values);
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty() && self.queries.is_empty() && self.lists.is_empty()
    }

    pub(super) fn has_lists(&self) -> bool {
        !self.lists.is_empty()
    }

    pub(super) fn list_values(&self) -> Vals {
        self.lists
            .iter()
            .map(|(name, values)| {
                let values = values.iter().cloned().map(Val::Str).collect();
                (name.clone(), values)
            })
            .collect()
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
}

impl ScopeVisitor<'_> {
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

/// Every use of a named import that another module's literals could close.
pub(in crate::embedded) fn import_requests(program: &Program<'_>) -> Vec<ImportRequest> {
    let mut names = FxHashMap::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned();
        for binding in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = binding {
                let imported = no_mistakes_ts_facts::ast::module_export_name(&named.imported);
                names.insert(
                    named.local.name.as_str(),
                    (specifier.clone(), imported.into_owned()),
                );
            }
        }
    }
    if names.is_empty() {
        return Vec::new();
    }
    let mut uses = Named::default();
    uses.visit_program(program);
    uses.found
        .extend(super::filtered::roots(program).map(|name| (name.to_owned(), ImportKind::Filter)));
    uses.found.sort();
    uses.found.dedup();
    uses.found
        .into_iter()
        .filter_map(|(local, kind)| {
            let (specifier, imported) = names.get(local.as_str())?.clone();
            Some(ImportRequest {
                specifier,
                imported,
                local,
                kind,
            })
        })
        .collect()
}

#[derive(Default)]
struct Named {
    found: Vec<(String, ImportKind)>,
}

impl<'a> Visit<'a> for Named {
    fn visit_ts_type_reference(&mut self, reference: &oxc_ast::ast::TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(name) = &reference.type_name {
            self.found.push((name.name.to_string(), ImportKind::Type));
        }
        walk::walk_ts_type_reference(self, reference);
    }
    fn visit_ts_type_query(&mut self, query: &oxc_ast::ast::TSTypeQuery<'a>) {
        if let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name {
            self.found.push((name.name.to_string(), ImportKind::Query));
        }
        walk::walk_ts_type_query(self, query);
    }
}
