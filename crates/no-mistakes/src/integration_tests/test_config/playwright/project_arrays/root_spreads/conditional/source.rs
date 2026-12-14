use super::Expression;
use crate::integration_tests::test_config::shared_project_arrays::static_initializer::source::{
    literal_key, static_data_property,
};
pub(super) use crate::integration_tests::test_config::shared_project_arrays::static_initializer::source::{
    resolve_source as source, Scope,
};

pub(super) fn safe_read(value: &Expression<'_>, scope: Scope<'_, '_>) -> bool {
    let (object, key) = match value {
        Expression::StaticMemberExpression(member) => {
            (&member.object, member.property.name.to_string())
        }
        Expression::ComputedMemberExpression(member) => {
            let Some(key) = literal_key(&member.expression) else {
                return false;
            };
            (&member.object, key)
        }
        _ => return true,
    };
    // Reading a stored value does not evaluate its initializer again.
    let Some(receiver) = source(object, scope) else {
        return false;
    };
    (key == "length" && matches!(receiver, Expression::ArrayExpression(_)))
        || static_data_property(receiver, &key).is_some()
}
