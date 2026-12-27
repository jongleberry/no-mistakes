//! Keep unresolved annotations separate from concrete rows. An unresolved
//! import must never provide a value to local SQL recovery.
use super::imported::{ImportKind, ImportedLiterals};
use super::{BindingIdentifier, Domains, ScopeVisitor, TSType, TSTypeQueryExprName};
use crate::fx::FxHashMap;
use oxc_ast::ast::{TSTypeName, TSTypeOperatorOperator};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) struct List {
    pub name: String,
    pub kind: ImportKind,
    pub find: Option<super::pending_find::Find>,
    pub lookup_binding: Option<u32>,
    pub lookup_guards: Vec<(String, super::DomainGuard)>,
    pub guards: Vec<super::DomainGuard>,
    pub predicates: Vec<super::filters::Predicate>,
    /// The rows of a local list of imported records; `name` is then local.
    pub records: Vec<super::records::Record>,
}

impl List {
    /// Every member of the imported `name`, as one kind of use reads it.
    pub(super) fn of(name: &str, kind: ImportKind) -> Self {
        Self {
            name: name.to_owned(),
            kind,
            find: None,
            lookup_binding: None,
            lookup_guards: Vec::new(),
            guards: Vec::new(),
            predicates: vec![],
            records: vec![],
        }
    }

    pub(in crate::embedded::walk) fn resolve(
        &self,
        imports: &ImportedLiterals,
    ) -> Option<Vec<String>> {
        if let Some(find) = &self.find {
            if self.records.is_empty() {
                let rows = imports.finds.get(&self.name)?;
                if self.kind == ImportKind::Lookup {
                    return super::keyed::project(rows, find, self, imports);
                }
                return find.resolve(rows, &self.guards);
            }
            // A guard on an unknown value must not drop its row.
            let hidden = |key: &str| self.records.iter().any(|r| r.hides(key, imports));
            if self.guards.iter().any(|guard| hidden(&guard.key)) {
                return None;
            }
            let rows: Vec<_> = self.records.iter().map(|r| r.row(imports)).collect();
            return find.resolve(&rows, &self.guards);
        }
        if self.predicates.iter().any(|p| p.reads_field()) {
            return None;
        }
        let mut values = imports.get(&self.name, self.kind)?.to_vec();
        values.retain(|v| {
            let item = |field: &str| field.is_empty().then_some(v.as_str());
            self.predicates.iter().all(|p| p.keeps(&item))
        });
        if values.is_empty() {
            return None;
        }
        if self.guards.is_empty() {
            return Some(values);
        }
        let rows =
            super::column::survivors(&values, |v| self.guards.iter().all(|g| g.accepts(Some(v))));
        Some(rows.into_iter().cloned().collect())
    }
}

#[derive(Default)]
pub(super) struct Deferred {
    /// Destructured binding position to key domain and imported function.
    pub lookup_sources: FxHashMap<u32, (u32, String)>,
    pub filtered: FxHashMap<String, List>,
    pub aliases: Vec<FxHashMap<String, Option<List>>>,
    pub bindings: Vec<FxHashMap<String, (u32, List)>>,
}
impl Domains {
    pub(in crate::embedded::walk) fn note_alias(&mut self, name: &str, list: Option<List>) {
        if let Some(frame) = self.deferred.aliases.last_mut() {
            frame.insert(name.to_owned(), list);
        }
    }
}
impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn pending_type(&self, ty: &TSType<'_>) -> Option<List> {
        let pending = &self.domains().deferred;
        match ty {
            TSType::TSTypeReference(r) if r.type_arguments.is_none() => {
                let TSTypeName::IdentifierReference(id) = &r.type_name else {
                    return None;
                };
                pending
                    .aliases
                    .iter()
                    .rev()
                    .find_map(|f| f.get(id.name.as_str()))?
                    .clone()
            }
            TSType::TSTypeOperatorType(op) if op.operator == TSTypeOperatorOperator::Keyof => {
                let TSType::TSTypeQuery(q) = &op.type_annotation else {
                    return None;
                };
                let TSTypeQueryExprName::IdentifierReference(id) = &q.expr_name else {
                    return None;
                };
                let name = id.name.as_str();
                (self.domain_scope(name).is_none_or(|s| s == 0)
                    && self.domains().import_names.contains(name))
                .then(|| List::of(name, ImportKind::Key))
            }
            TSType::TSIndexedAccessType(i)
                if matches!(i.index_type, TSType::TSNumberKeyword(_)) =>
            {
                let mut object = &i.object_type;
                while let TSType::TSParenthesizedType(p) = object {
                    object = &p.type_annotation;
                }
                let TSType::TSTypeQuery(q) = object else {
                    return None;
                };
                let TSTypeQueryExprName::IdentifierReference(id) = &q.expr_name else {
                    return None;
                };
                let name = id.name.as_str();
                if self.domain_scope(name).is_some_and(|s| s != 0) {
                    return None;
                }
                pending.filtered.get(name).cloned().or_else(|| {
                    self.domains()
                        .import_names
                        .contains(name)
                        .then(|| List::of(name, ImportKind::Query))
                })
            }
            _ => None,
        }
    }
    pub(super) fn defer_binding(&mut self, id: &BindingIdentifier<'_>, ty: &TSType<'_>) {
        if let Some(list) = self.pending_type(ty) {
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
    }
}

impl ScopeVisitor<'_> {
    // An unwritten parameter may become a primitive after the join. Keep it
    // out of stable_primitives until its annotation has actually resolved.
    pub(in crate::embedded::walk) fn defer_parameters(
        &mut self,
        params: &oxc_ast::ast::FormalParameters<'_>,
        writes: &crate::embedded::walk::stable_binds::Writes,
        body: Option<&oxc_ast::ast::FunctionBody<'_>>,
    ) {
        if self.domains().import_names.is_empty() {
            return;
        }
        if let Some(body) = body {
            self.bind_selectors(params, body);
        }
        let stable = writes.parameters(params, |_| true);
        for p in &params.items {
            let super::BindingPattern::BindingIdentifier(id) = &p.pattern else {
                continue;
            };
            if !p.optional
                && p.initializer.is_none()
                && stable.binary_search(&id.span.start).is_ok()
            {
                if let Some(ty) = &p.type_annotation {
                    self.defer_binding(id, &ty.type_annotation);
                }
            }
        }
    }
}
