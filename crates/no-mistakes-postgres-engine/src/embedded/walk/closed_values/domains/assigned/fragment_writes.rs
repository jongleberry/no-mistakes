//! Match a direct argument to the property a local parameter receives.
use super::{unwrap_ts_wrappers, ScopeVisitor};
use crate::embedded::tags::{
    fragments::{Read, Source},
    SqlTagNames,
};
use crate::fx::FxHashMap;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, VariableDeclarator};

type FieldWrites = FxHashMap<String, Vec<(u32, Source)>>;

#[derive(Default)]
pub(super) struct Writes {
    parameters: FxHashMap<(usize, String), Vec<Option<u32>>>,
    pub(super) arguments: FxHashMap<u32, Vec<Source>>,
    fields: FxHashMap<u32, FieldWrites>,
    pub(super) straight_line: FxHashMap<u32, usize>,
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
        timing: (u32, u32),
    ) {
        let (start, end) = timing;
        let Some(params) = self.parameters.get(&(callee.0, callee.1.to_owned())) else {
            return;
        };
        let Some(Some(at)) = params.get(index) else {
            return;
        };
        let Some(id) = tags.object_id(object, &[]) else {
            return;
        };
        let args = self.arguments.get(&end).map_or(&[][..], Vec::as_slice);
        for (field, source) in tags.parameter_writes(*at) {
            let value = tags.specialize(source, params, args);
            if !matches!(value, Source::Plain) {
                self.fields
                    .entry(id)
                    .or_default()
                    .entry(field.clone())
                    .or_default()
                    .push((start, value));
            }
        }
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn fragment_written(
        &self,
        read: &Read<'_, '_>,
    ) -> Option<crate::embedded::helpers::SiteArg> {
        use crate::embedded::helpers::SiteArg;
        let assigned = &self.domains().reassigned;
        let position = read.root.span.start;
        let site = *assigned.sites.get(&position)?;
        let owner = assigned.owner(site, read.root.name.as_str());
        let (field, path) = read.path.split_first()?;
        let object = self
            .functions
            .imported_sql_tags()
            .object_id(position, path)?;
        let mut imports = self
            .functions
            .imported_sql_tags()
            .field_imports(object, field, |at| {
                // A later write can still precede a captured read or a later
                // loop iteration. Discard only same-scope, non-loop writes.
                at <= position
                    || site != owner
                    || assigned.fragments.straight_line.get(&at) != Some(&site)
            });
        let writes = assigned
            .fragments
            .fields
            .get(&object)
            .and_then(|fields| fields.get(field.as_ref()))
            .into_iter()
            .flatten();
        for (first, source) in writes {
            if *first <= position || assigned.scopes[site].var != assigned.scopes[owner].var {
                let Source::Name(_, name) = source else {
                    return Some(SiteArg::Hidden);
                };
                imports.push(name.clone());
            }
        }
        (!imports.is_empty()).then_some(SiteArg::WrittenImports(imports.into()))
    }
}
