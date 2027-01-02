//! Per-file helper summaries, computed once with the rest of the walk.

use super::super::super::super::helpers::returns;
use super::super::super::super::helpers::split::compose;
use super::super::super::super::helpers::template::{self, TemplateHelper};
use super::super::super::super::helpers::{BuilderHelper, HelperSummary};
use super::provenance::RecoveredSql;
use super::reassigned::ReassignedNames;
use super::{LocalFunctions, Resolvable, MAX_RESOLVE_DEPTH};
use crate::fx::FxHashMap;
use oxc_ast::ast::{Expression, FormalParameters, Program};
use std::collections::HashMap;

/// What a helper body may call: other same-file helpers and template helpers.
pub(super) struct Callables<'r, 'a> {
    pub(super) raw: &'r HashMap<&'a str, Resolvable<'a>>,
    pub(super) templates: &'r FxHashMap<String, TemplateHelper>,
}

/// Literal-identifier templates declared at the top level and never reassigned.
pub(super) fn template_helpers(
    program: &Program<'_>,
    source: &str,
    reassigned: &ReassignedNames<'_>,
) -> FxHashMap<String, TemplateHelper> {
    let mut candidates = FxHashMap::default();
    let mut order = Vec::new();
    for (name, params, returned) in returns::collect(program) {
        if !reassigned.contains(name) && candidates.insert(name, (params, returned)).is_none() {
            order.push(name);
        }
    }
    let mut memo: FxHashMap<&str, Option<(TemplateHelper, u8)>> = FxHashMap::default();
    let mut visiting = Vec::new();
    for name in order {
        resolve_template(name, &candidates, source, &mut memo, &mut visiting);
    }
    memo.into_iter()
        .filter_map(|(name, entry)| Some((name.to_string(), entry?.0)))
        .collect()
}

fn resolve_template<'a>(
    name: &str,
    candidates: &FxHashMap<&'a str, (&'a FormalParameters<'a>, &'a Expression<'a>)>,
    source: &str,
    memo: &mut FxHashMap<&'a str, Option<(TemplateHelper, u8)>>,
    visiting: &mut Vec<&'a str>,
) -> Option<(TemplateHelper, u8)> {
    if let Some(cached) = memo.get(name) {
        let (helper, height) = cached.as_ref()?;
        return (visiting.len() + usize::from(*height) < usize::from(MAX_RESOLVE_DEPTH))
            .then(|| (helper.clone(), *height));
    }
    let (&key, &(params, returned)) = candidates.get_key_value(name)?;
    if visiting.contains(&key) || visiting.len() >= usize::from(MAX_RESOLVE_DEPTH) {
        return None;
    }
    visiting.push(key);
    let mut height = 0u8;
    let result = template::summarize(params, returned, source, &mut |callee| {
        let (helper, child_height) = resolve_template(callee, candidates, source, memo, visiting)?;
        height = height.max(child_height.saturating_add(1));
        Some(helper)
    })
    .map(|helper| (helper, height));
    visiting.pop();
    if result.is_some() || visiting.is_empty() {
        memo.insert(key, result.clone());
    }
    result
}

impl LocalFunctions {
    /// Every helper in this file that an importer could call, by local name.
    pub(crate) fn exported_helpers(&self) -> FxHashMap<String, HelperSummary> {
        let mut summaries = FxHashMap::default();
        for (name, template) in &self.templates {
            summaries.insert(name.clone(), HelperSummary::Template(template.clone()));
        }
        for (name, sql) in &self.resolved {
            summaries.insert(name.clone(), HelperSummary::Static(sql.clone()));
        }
        for (name, builder) in &self.parameter_builders {
            // A fixed exported suffix cannot represent caller-supplied fields.
            if builder.has_guards() {
                continue;
            }
            let suffix = compose(builder.fragments.iter().map(|fragment| RecoveredSql {
                invocations: Default::default(),
                sql: fragment.sql.clone(),
                line: fragment.line,
                positions: fragment.positions.clone(),
                origins: fragment.origins.clone(),
            }));
            summaries.insert(
                name.clone(),
                HelperSummary::Builder(BuilderHelper {
                    parameter_index: builder.parameter_index,
                    parameter_count: builder.parameter_count,
                    suffix: suffix.unwrap_or_else(|| RecoveredSql {
                        invocations: Default::default(),
                        sql: String::new(),
                        line: 1,
                        positions: Vec::new(),
                        origins: Vec::new(),
                    }),
                }),
            );
        }
        summaries
    }
}
