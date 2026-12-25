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
        if !reassigned.contains(name) {
            if candidates.insert(name, (params, returned)).is_none() {
                order.push(name);
            }
        }
    }
    let mut memo: FxHashMap<&str, Option<TemplateHelper>> = FxHashMap::default();
    let mut visiting = Vec::new();
    for name in order {
        resolve_template(name, &candidates, source, &mut memo, &mut visiting);
    }
    memo.into_iter()
        .filter_map(|(name, helper)| Some((name.to_string(), helper?)))
        .collect()
}

fn resolve_template<'a>(
    name: &str,
    candidates: &FxHashMap<&'a str, (&'a FormalParameters<'a>, &'a Expression<'a>)>,
    source: &str,
    memo: &mut FxHashMap<&'a str, Option<TemplateHelper>>,
    visiting: &mut Vec<&'a str>,
) -> Option<TemplateHelper> {
    if let Some(cached) = memo.get(name) {
        return cached.clone();
    }
    let (&key, &(params, returned)) = candidates.get_key_value(name)?;
    if visiting.contains(&key) || visiting.len() >= MAX_RESOLVE_DEPTH as usize {
        return None;
    }
    visiting.push(key);
    let result = template::summarize(params, returned, source, &mut |callee| {
        resolve_template(callee, candidates, source, memo, visiting)
    });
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
