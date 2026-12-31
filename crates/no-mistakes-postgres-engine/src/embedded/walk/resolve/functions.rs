mod async_silent;
mod bodies;
mod body;
mod call;
mod collect;
mod collection;
mod exports;
mod frozen;
mod identifier_clauses;
mod parameter;
mod projected;
mod records;
use records::Returned;
mod positions;
mod programs;
pub mod provenance;
pub mod reassigned;
mod shadows;
#[cfg(test)]
mod tests;
use super::super::super::helpers::template::TemplateHelper;
use super::super::super::options::TrustedSqlTag;
use super::super::super::tags::SqlTagNames;
use super::ScopeVisitor;
use crate::embedded::{source_positions, EmbeddedSqlKind, EmbeddedSqlSourcePosition};
use crate::fx::FxHashMap;
use exports::{template_helpers, Callables};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression, FormalParameters, FunctionBody, Program};
use reassigned::ReassignedNames;
pub use shadows::looks_like_tag_implementation;
use shadows::TagShadows;
use std::collections::HashMap;
pub(super) const MAX_RESOLVE_DEPTH: u8 = 8;
/// Read-only summaries shared by executor profiles with identical tag settings.
#[doc(hidden)]
pub struct FunctionFacts {
    pub(in crate::embedded::walk) returned_factories: FxHashMap<String, String>,
    records: FxHashMap<String, records::Fields>,
    resolved: FxHashMap<String, provenance::RecoveredSql>,
    guarded_identifiers: FxHashMap<String, Vec<String>>,
    templates: FxHashMap<String, TemplateHelper>,
    parameter_builders: HashMap<String, parameter::ParameterBuilder>,
    tag_shadows: TagShadows,
    declared_elsewhere: crate::fx::FxHashSet<String>,
}

impl std::ops::Deref for LocalFunctions {
    type Target = FunctionFacts;
    fn deref(&self) -> &Self::Target {
        &self.facts
    }
}

// Each walk owns its joins and exported maps. Program edits use Arc::make_mut.
#[derive(Clone)]
pub struct LocalFunctions {
    projected: FxHashMap<String, (String, Vec<super::super::variants::Recovered>)>,
    facts: std::sync::Arc<FunctionFacts>,
    programs: FxHashMap<String, std::sync::Arc<super::super::super::helpers::program::Program>>,
    silent: programs::Silent,
    /// Constant `.join()` calls the walk proved, for `programs`.
    pub(in crate::embedded::walk) joins: FxHashMap<(u32, u32), String>,
}
pub(super) struct Resolvable<'a> {
    params: &'a FormalParameters<'a>,
    body: &'a FunctionBody<'a>,
}
impl LocalFunctions {
    pub fn collect_heads(program: &Program<'_>, trusted_sql_tags: &[TrustedSqlTag]) -> Self {
        Self::collect_heads_with_raw(program, trusted_sql_tags, &[])
    }
    pub fn collect_heads_with_raw(
        program: &Program<'_>,
        trusted: &[TrustedSqlTag],
        raw: &[TrustedSqlTag],
    ) -> Self {
        Self {
            projected: Default::default(),
            facts: std::sync::Arc::new(FunctionFacts {
                returned_factories: Default::default(),
                records: Default::default(),
                resolved: Default::default(),
                guarded_identifiers: Default::default(),
                templates: Default::default(),
                parameter_builders: Default::default(),
                tag_shadows: TagShadows::collect(
                    program,
                    trusted,
                    raw,
                    &super::super::super::bindings::sql_statement_type_bindings(program),
                    false,
                ),
                declared_elsewhere: bodies::collect(program),
            }),
            programs: Default::default(),
            silent: Default::default(),
            joins: Default::default(),
        }
    }
    pub fn has_static_helper(&self, name: &str) -> bool {
        self.resolved.contains_key(name) || self.templates.contains_key(name)
    }

    pub fn collect_with_raw(
        program: &Program<'_>,
        source: &str,
        trusted: &[TrustedSqlTag],
        raw: &[TrustedSqlTag],
    ) -> Self {
        collection::collect(program, source, trusted, raw)
    }
    pub fn is_parameter_builder(&self, name: &str) -> bool {
        self.parameter_builders.contains_key(name)
    }

    pub(in crate::embedded::walk) fn parameter_builder(
        &self,
        name: &str,
    ) -> Option<&parameter::ParameterBuilder> {
        self.parameter_builders.get(name)
    }

    pub(in crate::embedded::walk) fn projects_sql_fields(&self, name: &str) -> bool {
        self.programs
            .get(name)
            .is_some_and(|p| p.projects_sql_fields())
    }

    pub fn is_tag_shadowed(&self, name: &str) -> bool {
        self.tag_shadows.contains(name)
    }

    pub fn imported_sql_tags(&self) -> &SqlTagNames {
        self.tag_shadows.imported_tags()
    }
}
pub(super) fn shadows_param(resolvable: &Resolvable<'_>, name: &str) -> bool {
    let mut shadows = false;
    let mut check = |bound: &str| shadows |= bound == name;
    for param in &resolvable.params.items {
        super::for_each_bound_name(&param.pattern, &mut check);
    }
    if let Some(rest) = &resolvable.params.rest {
        super::for_each_bound_name(&rest.rest.argument, &mut check);
    }
    shadows
}

fn resolve_named(
    name: &str,
    source: &str,
    depth: u8,
    callables: &Callables<'_, '_>,
    resolving: &mut Vec<String>,
    tag_shadows: &TagShadows,
) -> Option<Returned> {
    if resolving.iter().any(|seen| seen == name) {
        return None;
    }
    let resolvable = callables.raw.get(name)?;
    resolving.push(name.to_string());
    let mut lookup = |call: &CallExpression<'_>, callee: &str, depth: u8| {
        if shadows_param(resolvable, callee) {
            return None;
        }
        if let Some(template) = callables.templates.get(callee) {
            return call::apply_template(template, call, source);
        }
        let Returned::Sql(text) =
            resolve_named(callee, source, depth, callables, resolving, tag_shadows)?
        else {
            return None;
        };
        let mut shadowed = |tag: &str| shadows_param(resolvable, tag) || tag_shadows.contains(tag);
        let hidden = call::hides_fragment(&text, call, &mut shadowed, tag_shadows.imported_tags());
        let imported = text
            .sql
            .contains(crate::embedded::placeholders::INTERNAL_PLACEHOLDER)
            && super::super::imported::passes_import(call, &|name| {
                tag_shadows.bindings.contains(name) && !shadows_param(resolvable, name)
            });
        (!hidden && !imported).then_some(text)
    };
    let mut is_shadowed = |tag: &str| shadows_param(resolvable, tag) || tag_shadows.contains(tag);
    let text = body::resolve(
        resolvable,
        source,
        depth,
        &mut lookup,
        &mut is_shadowed,
        tag_shadows.imported_tags(),
    );
    resolving.pop();
    text
}
