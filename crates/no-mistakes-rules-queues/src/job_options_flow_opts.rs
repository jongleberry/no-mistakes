use super::super::walk::{read, read_member};
use crate::extract_model::JobOptionEvidence;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

pub(super) fn flow_opts(
    object: &ObjectExpression<'_>,
    bindings: &ObjectBindings<'_>,
) -> Option<JobOptionEvidence> {
    let mut evidence = JobOptionEvidence::default();
    let mut pending = Vec::new();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
                    Some("opts") => {
                        evidence = read(&property.value, bindings);
                        pending.clear();
                    }
                    Some(_) => {}
                    None => return None,
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                match no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref() {
                    Some("opts") | None => return None,
                    Some(_) => {}
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                match spread.argument.get_inner_expression() {
                    Expression::ObjectExpression(inner) => {
                        if let Some(member) = read_member(inner, "opts", bindings) {
                            evidence = member;
                            pending.clear();
                        }
                    }
                    Expression::Identifier(id) => pending.push((&**id).into()),
                    _ => return None,
                }
            }
        }
    }
    if !pending.is_empty() {
        evidence.member = Some("opts".to_string());
        evidence.spreads = pending;
    }
    Some(evidence)
}
