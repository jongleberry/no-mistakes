use super::super::super::extract_model::{FactoryBodyDefaults, JobOptionEvidence, PassthroughKind};
use super::super::super::extract_visitor::QueueVisitor;
use super::super::defaults::{option_keys_evidence, queue_defaults_with_flag};
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ChainElement, Expression, ObjectExpression, ObjectPropertyKind};

pub(super) fn inspect_options_object(
    visitor: &QueueVisitor<'_>,
    object: &ObjectExpression<'_>,
    param_index: &impl Fn(&str) -> Option<usize>,
) -> FactoryBodyDefaults {
    let mut evidence: Option<JobOptionEvidence> = None;
    let mut passthrough: Option<(usize, PassthroughKind)> = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) => match property_key_name(&prop.key) {
                Some(key) if key == "defaultJobOptions" => {
                    let (ev, merged) = read_default_member(visitor, &prop.value, param_index);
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
                if let Expression::Identifier(id) = inner {
                    if let Some(index) = param_index(id.name.as_str()) {
                        passthrough = Some((index, PassthroughKind::OptionsAfterDefaults));
                        continue;
                    }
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
    param_index: &impl Fn(&str) -> Option<usize>,
) -> (JobOptionEvidence, Option<(usize, PassthroughKind)>) {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expr) else {
        return (option_keys_evidence(expr, &visitor.object_bindings), None);
    };
    let mut out = JobOptionEvidence::default();
    let mut merged = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(prop) => match property_key_name(&prop.key) {
                Some(name) => {
                    out.keys.insert(name.into_owned());
                }
                None => out.open = true,
            },
            ObjectPropertyKind::MethodProperty(prop) => match property_key_name(&prop.key) {
                Some(name) => {
                    out.keys.insert(name.into_owned());
                }
                None => out.open = true,
            },
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(index) = param_default_job_options(&spread.argument, param_index) {
                    merged = Some((index, PassthroughKind::MergeIntoDefaults));
                } else {
                    out.absorb(&option_keys_evidence(
                        &spread.argument,
                        &visitor.object_bindings,
                    ));
                }
            }
        }
    }
    (out, merged)
}

fn param_default_job_options(
    expr: &Expression<'_>,
    param_index: &impl Fn(&str) -> Option<usize>,
) -> Option<usize> {
    let member = match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(member) => member,
        Expression::ChainExpression(chain) => {
            let ChainElement::StaticMemberExpression(member) = &chain.expression else {
                return None;
            };
            member
        }
        _ => return None,
    };
    if member.property.name != "defaultJobOptions" {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    param_index(id.name.as_str())
}
