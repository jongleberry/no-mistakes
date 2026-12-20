//! Literal lists and string types a file takes from another module.
//!
//! The walk sees one file, so it records which imported names could be closed
//! sets. The request-wide projection resolves them and fills deferred templates.
use super::{Program, Row, Rows, ScopeVisitor, Statement};
use crate::fx::FxHashMap;

use oxc_ast::ast::ImportDeclarationSpecifier;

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

    pub(super) fn get(&self, name: &str, kind: ImportKind) -> Option<&Vec<String>> {
        match kind {
            ImportKind::Type => &self.types,
            ImportKind::Query => &self.queries,
            ImportKind::Filter => &self.lists,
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
            Some(super::deferred::List {
                name: name.to_owned(),
                kind: ImportKind::Type,
                guards: Vec::new(),
                predicates: vec![],
            }),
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
        Some(std::sync::Arc::new(Rows {
            items,
            count: values.len(),
        }))
    }
}

/// Every use of a named import that another module's literals could close.
pub(in crate::embedded) fn import_requests(
    facts: &crate::embedded::EmbeddedSqlFileFacts,
    program: &Program<'_>,
) -> Vec<ImportRequest> {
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
    let mut uses = Vec::new();
    collect_requests(facts, &mut uses);
    if let Some(trusted) = &facts.pending_relative.export_trust {
        collect_requests(&trusted.facts, &mut uses);
    }
    uses.sort();
    uses.dedup();
    uses.into_iter()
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

fn collect_requests(
    facts: &crate::embedded::EmbeddedSqlFileFacts,
    uses: &mut Vec<(String, ImportKind)>,
) {
    for call in facts
        .calls
        .iter()
        .chain(facts.pending_relative.calls.iter().map(|p| &p.call))
    {
        if let Some(template) = &call.deferred_template {
            template.requests(uses);
        }
    }
}
