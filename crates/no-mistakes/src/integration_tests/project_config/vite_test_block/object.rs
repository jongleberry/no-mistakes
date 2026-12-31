use super::evidence::{identifier_evidence, Bindings, TestBlockEvidence};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared::property_key_name;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeSet;

pub(super) fn object_evidence<'a>(
    object: &'a ObjectExpression<'a>,
    bindings: &Bindings<'a>,
    seen: &mut BTreeSet<String>,
) -> TestBlockEvidence {
    let mut evidence = TestBlockEvidence::Absent;
    for property in &object.properties {
        evidence = evidence.join(match property {
            ObjectPropertyKind::ObjectProperty(property) => {
                let key = property_key_name(&property.key);
                if key.as_deref() == Some("test") {
                    test_value_evidence(&property.value, bindings, seen)
                } else if property.key.is_computed() && key.is_none() {
                    TestBlockEvidence::Inconclusive
                } else {
                    TestBlockEvidence::Absent
                }
            }
            ObjectPropertyKind::MethodProperty(property) => {
                let key = property_key_name(&property.key);
                if key.as_deref() == Some("test") || (property.key.is_computed() && key.is_none()) {
                    TestBlockEvidence::Inconclusive
                } else {
                    TestBlockEvidence::Absent
                }
            }
            ObjectPropertyKind::SpreadProperty(_) => TestBlockEvidence::Inconclusive,
        });
    }
    evidence
}

fn test_value_evidence<'a>(
    expression: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    seen: &mut BTreeSet<String>,
) -> TestBlockEvidence {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(_) => TestBlockEvidence::Present,
        Expression::Identifier(identifier) => identifier_evidence(
            identifier.name.as_str(),
            bindings,
            seen,
            test_value_evidence,
        ),
        Expression::CallExpression(_)
        | Expression::StaticMemberExpression(_)
        | Expression::ComputedMemberExpression(_)
        | Expression::ConditionalExpression(_)
        | Expression::LogicalExpression(_) => TestBlockEvidence::Inconclusive,
        _ => TestBlockEvidence::Absent,
    }
}
