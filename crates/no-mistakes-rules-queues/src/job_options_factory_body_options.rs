use super::super::super::extract_model::{
    FactoryBodyDefaults, JobOptionEvidence, Passthrough, PassthroughKind,
};
use super::super::super::extract_visitor::QueueVisitor;
use super::super::defaults::{option_keys_evidence, queue_defaults_with_flag};
use super::super::retention_read::from_properties;
use super::params::Params;
use crate::object_bindings::ObjectBindings;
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
                    let index = found.index;
                    if passthrough.is_some_and(|earlier| earlier.index != index) {
                        evidence = Some(JobOptionEvidence::open());
                        passthrough = None;
                    } else {
                        passthrough = Some(found);
                    }
                    continue;
                }
                if cannot_set_defaults(inner, &visitor.object_bindings) {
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
    let mut entries = object.properties.iter().enumerate();
    let Some((at, mut passed)) = entries.find_map(|(at, property)| Some((at, merges(property)?)))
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
    for property in &object.properties[at + 1..] {
        let mut set = from_properties(std::slice::from_ref(property), bindings);
        if !names_its_key(property) {
            // An object that is not read may set nothing, so the caller's value stays.
            set.forget_unknown();
        }
        passed.after.absorb(&set, false);
    }
    (out, Some(passed))
}

fn names_its_key(property: &ObjectPropertyKind<'_>) -> bool {
    match property {
        ObjectPropertyKind::ObjectProperty(prop) => property_key_name(&prop.key).is_some(),
        ObjectPropertyKind::MethodProperty(prop) => property_key_name(&prop.key).is_some(),
        ObjectPropertyKind::SpreadProperty(_) => false,
    }
}

/// `isTest && { prefix: "t" }`: no value that is spread holds `defaultJobOptions`.
fn cannot_set_defaults(expr: &Expression<'_>, bindings: &ObjectBindings<'_>) -> bool {
    let all = |values: [&Expression<'_>; 2]| {
        values
            .iter()
            .all(|value| cannot_set_defaults(value, bindings))
    };
    match unwrap_ts_wrappers(expr) {
        // The left side is spread only when it is falsy, which adds nothing.
        Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
            cannot_set_defaults(&logical.right, bindings)
        }
        Expression::LogicalExpression(logical) => all([&logical.left, &logical.right]),
        Expression::ConditionalExpression(choice) => all([&choice.consequent, &choice.alternate]),
        Expression::BooleanLiteral(_) | Expression::NullLiteral(_) => true,
        Expression::Identifier(id) if id.name == "undefined" => true,
        value => !queue_defaults_with_flag(value, bindings).0,
    }
}
