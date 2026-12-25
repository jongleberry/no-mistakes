use super::super::super::extract_model::{
    FactoryBodyDefaults, JobOptionEvidence, Passthrough, PassthroughKind,
};
use super::super::super::extract_visitor::QueueVisitor;
use super::super::defaults::{option_keys_evidence, queue_defaults_with_flag};
use super::super::retention_read::from_properties;
use super::params::Params;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind};

pub(super) fn inspect_options_object(
    visitor: &QueueVisitor<'_>,
    object: &ObjectExpression<'_>,
    params: &Params,
) -> FactoryBodyDefaults {
    let mut evidence: Option<JobOptionEvidence> = None;
    let mut passthrough: Option<Passthrough> = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) => match property_key_name(&prop.key) {
                Some(key) if key == "defaultJobOptions" => {
                    let (ev, merged) = read_default_member(visitor, &prop.value, params);
                    evidence = Some(ev);
                    passthrough = merged;
                }
                Some(_) => {}
                None => {
                    evidence = Some(JobOptionEvidence::open());
                    passthrough = None;
                }
            },
            ObjectPropertyKind::MethodProperty(prop) => match property_key_name(&prop.key) {
                Some(key) if key == "defaultJobOptions" => {
                    evidence = Some(JobOptionEvidence::open());
                    passthrough = None;
                }
                Some(_) => {}
                None => {
                    evidence = Some(JobOptionEvidence::open());
                    passthrough = None;
                }
            },
            ObjectPropertyKind::SpreadProperty(spread) => {
                let inner = unwrap_ts_wrappers(&spread.argument);
                if params.is_rest(inner) {
                    continue;
                }
                if let Some(found) = params.options(inner) {
                    // Only one parameter is followed to the call.
                    if passthrough.is_some_and(|earlier| earlier.index != found.index) {
                        evidence = Some(JobOptionEvidence::open());
                    }
                    passthrough = Some(found);
                    continue;
                }
                let (sets, ev) = queue_defaults_with_flag(inner, &visitor.object_bindings);
                if sets {
                    evidence = Some(ev);
                    passthrough = None;
                }
            }
        }
    }
    FactoryBodyDefaults {
        evidence: evidence.unwrap_or_default(),
        passthrough,
    }
}

fn read_default_member(
    visitor: &QueueVisitor<'_>,
    expr: &Expression<'_>,
    params: &Params,
) -> (JobOptionEvidence, Option<Passthrough>) {
    let bindings = &visitor.object_bindings;
    let replaces = |expr| params.defaults(expr, PassthroughKind::OptionsAfterDefaults);
    let expr = unwrap_ts_wrappers(expr);
    if let Some(passed) = replaces(expr) {
        return (JobOptionEvidence::default(), Some(passed));
    }
    let object = match expr {
        Expression::LogicalExpression(logical) if logical.operator != LogicalOperator::And => {
            return match replaces(&logical.left) {
                Some(passed) => (option_keys_evidence(&logical.right, bindings), Some(passed)),
                None => (JobOptionEvidence::open(), None),
            };
        }
        Expression::ObjectExpression(object) => object,
        _ => return (option_keys_evidence(expr, bindings), None),
    };
    let merges = |property: &ObjectPropertyKind<'_>| match property {
        ObjectPropertyKind::SpreadProperty(spread) => {
            params.defaults(&spread.argument, PassthroughKind::MergeIntoDefaults)
        }
        _ => None,
    };
    let merged = object.properties.iter().enumerate();
    let Some((at, mut passed)) = merged
        .filter_map(|(at, property)| Some((at, merges(property)?)))
        .next()
    else {
        return (option_keys_evidence(expr, bindings), None);
    };
    let mut out = JobOptionEvidence::default();
    for (index, property) in object.properties.iter().enumerate() {
        let key = match property {
            ObjectPropertyKind::ObjectProperty(prop) => property_key_name(&prop.key),
            ObjectPropertyKind::MethodProperty(prop) => property_key_name(&prop.key),
            ObjectPropertyKind::SpreadProperty(spread) => {
                if index != at {
                    out.absorb(&option_keys_evidence(&spread.argument, bindings));
                }
                continue;
            }
        };
        match key {
            Some(name) => {
                out.keys.insert(name.into_owned());
            }
            None => out.open = true,
        }
    }
    // The last value wins, so the merge needs what stands before and after it.
    out.retention = from_properties(&object.properties[..at], bindings);
    passed.after = from_properties(&object.properties[at + 1..], bindings);
    (out, Some(passed))
}
