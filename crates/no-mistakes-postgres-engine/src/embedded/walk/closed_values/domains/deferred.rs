//! Keep unresolved annotations separate from concrete rows. An unresolved
//! import must never provide a value to local SQL recovery.
use super::imported::{ImportKind, ImportedLiterals};
use super::{
    unwrap_ts_wrappers, BindingIdentifier, Domains, Expression, ScopeVisitor, TSType,
    TSTypeQueryExprName,
};
use crate::fx::FxHashMap;
use oxc_ast::ast::TSTypeName;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::embedded::walk) struct List {
    pub name: String,
    pub kind: ImportKind,
    pub guards: Vec<super::DomainGuard>,
    pub predicates: Vec<(String, bool)>,
}

impl List {
    pub(in crate::embedded::walk) fn resolve(
        &self,
        imports: &ImportedLiterals,
    ) -> Option<Vec<String>> {
        let mut values = imports.get(&self.name, self.kind)?.to_vec();
        values.retain(|v| {
            self.predicates
                .iter()
                .all(|(key, include)| (v == key) == *include)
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
                    self.domains().import_names.contains(name).then(|| List {
                        name: name.to_owned(),
                        kind: ImportKind::Query,
                        guards: Vec::new(),
                        predicates: vec![],
                    })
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
    pub(in crate::embedded::walk) fn deferred_column(
        &self,
        expr: &Expression<'_>,
    ) -> Option<(u32, List)> {
        let (id, list) = self.deferred_binding(expr)?;
        let mut column = list.clone();
        column.guards.extend(
            self.domains()
                .domain_guards
                .iter()
                .filter(|g| g.domain == *id && g.key.is_empty())
                .cloned(),
        );
        Some((*id, column))
    }

    pub(super) fn deferred_binding(&self, expr: &Expression<'_>) -> Option<&(u32, List)> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        let name = id.name.as_str();
        self.domains()
            .deferred
            .bindings
            .get(self.domain_scope(name)?)?
            .get(name)
    }
}

impl ScopeVisitor<'_> {
    // An unwritten parameter may become a primitive after the join. Keep it
    // out of stable_primitives until its annotation has actually resolved.
    pub(in crate::embedded::walk) fn defer_parameters(
        &mut self,
        params: &oxc_ast::ast::FormalParameters<'_>,
        writes: &crate::embedded::walk::stable_binds::Writes,
    ) {
        if self.domains().import_names.is_empty() {
            return;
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
