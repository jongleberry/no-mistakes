//! Class fields, and the calls that read them.

use super::project_calls::project_arg_expr;
use super::project_facts::project_construct_at;
use no_mistakes_core::codebase::dependencies::extract::ValueFlowFacts;
use no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use no_mistakes_postgres_rules::held_client::model::{
    ArgExpr, CallSite, ClassField, FieldWrite, FileId,
};

pub(super) fn project_class_fields(
    flow: &ValueFlowFacts,
    construct_sites: &FxHashMap<u32, &ResolvedCallSite>,
    resolve_spec: &impl Fn(&str) -> Option<FileId>,
) -> Vec<ClassField> {
    flow.held_client
        .class
        .fields
        .iter()
        .map(|field| ClassField {
            class: field.class,
            name: field.name.clone(),
            type_name: field.type_name.clone(),
            construct: field
                .constructed
                .and_then(|(start, _)| project_construct_at(start, construct_sites, resolve_spec)),
            value: field.value.as_ref().map(project_arg_expr),
        })
        .collect()
}

pub(super) fn project_field_writes(flow: &ValueFlowFacts) -> Vec<FieldWrite> {
    flow.held_client
        .class
        .writes
        .iter()
        .map(|write| FieldWrite {
            class: write.class,
            name: write.name.clone(),
            offset: write.offset,
            until: write.until,
        })
        .collect()
}

/// Value expressions drop `this`, so put each field back where the call reads it.
pub(super) fn apply_field_calls(flow: &ValueFlowFacts, sites: &mut [CallSite]) {
    // `this.name` of a method stays as it was: only a field with evidence can be a pool.
    let fields: FxHashSet<(u32, &str)> = flow
        .held_client
        .class
        .fields
        .iter()
        .map(|field| (field.class, field.name.as_str()))
        .collect();
    for site in sites {
        let Some(call) = flow.held_client.class.calls.get(&(site.offset, site.end)) else {
            continue;
        };
        let field = |name: &String, at: u32| ArgExpr::Field {
            class: call.class,
            name: name.clone(),
            at,
        };
        let known = |name: &String| fields.contains(&(call.class, name.as_str()));
        if let (Some(read), ArgExpr::Member(receiver, member)) =
            (&call.receiver, &mut site.callee_expr)
        {
            if known(&read.name) {
                **receiver = field(&read.name, read.at);
                // The callee name has no spelling for a `#private` member.
                if read.name.starts_with('#') {
                    site.source_callee = format!("this.{}.{member}", read.name);
                }
            }
        }
        for (index, read) in &call.arguments {
            let at = site.bound_count + index;
            if known(&read.name) && site.spread_at.is_none_or(|spread| at < spread) {
                if let Some(argument) = site.arguments.get_mut(at) {
                    *argument = field(&read.name, read.at);
                }
            }
        }
    }
}
