use super::super::ExprMap;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

#[derive(Clone, Copy)]
pub(in crate::integration_tests::test_config) struct Scope<'s, 'a> {
    pub(in crate::integration_tests::test_config) local: &'s ExprMap<'a>,
    pub(in crate::integration_tests::test_config) outer: &'s ExprMap<'a>,
    pub(in crate::integration_tests::test_config) shadows_process: bool,
    pub(in crate::integration_tests::test_config) shadows_undefined: bool,
}

impl<'s, 'a> Scope<'s, 'a> {
    pub(in crate::integration_tests::test_config) fn new(
        local: &'s ExprMap<'a>,
        outer: &'s ExprMap<'a>,
    ) -> Self {
        Self {
            local,
            outer,
            shadows_process: false,
            shadows_undefined: false,
        }
    }

    pub(in crate::integration_tests::test_config) fn with_extra_shadows(
        mut self,
        shadows_process: bool,
        shadows_undefined: bool,
    ) -> Self {
        self.shadows_process |= shadows_process;
        self.shadows_undefined |= shadows_undefined;
        self
    }

    pub(in crate::integration_tests::test_config) fn shadows(&self, name: &str) -> bool {
        self.local.contains_key(name)
            || self.outer.contains_key(name)
            || (name == "process" && self.shadows_process)
            || (name == "undefined" && self.shadows_undefined)
    }
}

pub(in crate::integration_tests::test_config) fn literal_key(
    value: &Expression<'_>,
) -> Option<String> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(key) => Some(key.value.as_str()?.to_owned()),
        Expression::NumericLiteral(key) => Some(key.value.to_string()),
        _ => None,
    }
}

pub(in crate::integration_tests::test_config) fn is_process_env_prop(
    value: &Expression<'_>,
    scope: Scope<'_, '_>,
) -> bool {
    let object = match unwrap_ts_wrappers(value) {
        Expression::StaticMemberExpression(member) => &member.object,
        Expression::ComputedMemberExpression(member)
            if literal_key(&member.expression).is_some() =>
        {
            &member.object
        }
        _ => return false,
    };
    let Expression::StaticMemberExpression(env) = unwrap_ts_wrappers(object) else {
        return false;
    };
    env.property.name == "env"
        && matches!(
            unwrap_ts_wrappers(&env.object),
            Expression::Identifier(id) if id.name == "process" && !scope.shadows("process")
        )
}
