//! Match a direct argument to the property a local parameter receives.
use super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::embedded::tags::{fragments::Read, SqlTagNames};
use crate::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, VariableDeclarator};

#[derive(Default)]
pub(super) struct Writes {
    parameters: FxHashMap<(usize, String), Vec<Option<u32>>>,
    fields: FxHashMap<u32, FxHashMap<String, u32>>,
}

impl Writes {
    pub(super) fn register(&mut self, owner: usize, name: &str, params: &FormalParameters<'_>) {
        let offsets = params
            .items
            .iter()
            .map(|param| match &param.pattern {
                BindingPattern::BindingIdentifier(id) => Some(id.span.start),
                _ => None,
            })
            .collect();
        self.parameters.insert((owner, name.to_owned()), offsets);
    }

    pub(super) fn declaration(&mut self, owner: usize, decl: &VariableDeclarator<'_>) {
        let BindingPattern::BindingIdentifier(id) = &decl.id else {
            return;
        };
        let params = match decl.init.as_ref().map(unwrap_ts_wrappers) {
            Some(Expression::ArrowFunctionExpression(arrow)) => &arrow.params,
            Some(Expression::FunctionExpression(function)) => &function.params,
            _ => return,
        };
        self.register(owner, id.name.as_str(), params);
    }

    pub(super) fn note(
        &mut self,
        tags: &SqlTagNames,
        callee: (usize, &str),
        index: usize,
        object: u32,
        start: u32,
    ) {
        let Some(Some(at)) = self
            .parameters
            .get(&(callee.0, callee.1.to_owned()))
            .and_then(|params| params.get(index))
        else {
            return;
        };
        if let Some(fields) = tags.parameter_writes(*at) {
            let Some(id) = tags.object_id(object, &[]) else {
                return;
            };
            let writes = self.fields.entry(id).or_default();
            for field in fields {
                let first = writes.entry(field.clone()).or_insert(start);
                *first = (*first).min(start);
            }
        }
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn fragment_written(&self, read: &Read<'_, '_>) -> bool {
        let assigned = &self.domains().reassigned;
        let position = read.root.span.start;
        let name = read.root.name.as_str();
        let Some(&site) = assigned.sites.get(&position) else {
            return false;
        };
        let owner = assigned.owner(site, name);
        let Some((field, path)) = read.path.split_first() else {
            return false;
        };
        let tags = self.functions.imported_sql_tags();
        let Some(object) = tags.object_id(position, path) else {
            return false;
        };
        assigned
            .fragments
            .fields
            .get(&object)
            .and_then(|fields| fields.get(field.as_ref()))
            .is_some_and(|&first| {
                first <= position || assigned.scopes[site].var != assigned.scopes[owner].var
            })
    }
}
