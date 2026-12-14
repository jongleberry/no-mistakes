use super::super::{ExprMap, FnMap, ImportBinding};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(in crate::integration_tests::test_config) struct Scope<'s, 'a> {
    pub(in crate::integration_tests::test_config) local: &'s ExprMap<'a>,
    pub(in crate::integration_tests::test_config) outer: &'s ExprMap<'a>,
    pub(in crate::integration_tests::test_config) shadows_process: bool,
    pub(in crate::integration_tests::test_config) shadows_undefined: bool,
    outer_shadows_process: bool,
    outer_shadows_undefined: bool,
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
            outer_shadows_process: false,
            outer_shadows_undefined: false,
        }
    }

    pub(in crate::integration_tests::test_config) fn from_context(
        local: &'s ExprMap<'a>,
        outer: &'s ExprMap<'a>,
        functions: &FnMap<'_>,
        imports: &BTreeMap<String, ImportBinding>,
    ) -> Self {
        let outer_shadows_process = builtin_shadowed(functions, imports, "process");
        let outer_shadows_undefined = builtin_shadowed(functions, imports, "undefined");
        Self {
            local,
            outer,
            shadows_process: outer_shadows_process,
            shadows_undefined: outer_shadows_undefined,
            outer_shadows_process,
            outer_shadows_undefined,
        }
    }

    pub(in crate::integration_tests::test_config) fn with_local_shadows(
        mut self,
        shadows_process: bool,
        shadows_undefined: bool,
    ) -> Self {
        self.shadows_process |= shadows_process;
        self.shadows_undefined |= shadows_undefined;
        self
    }

    pub(in crate::integration_tests::test_config) fn in_outer(
        self,
        empty: &'s ExprMap<'a>,
    ) -> Self {
        Self {
            local: empty,
            outer: self.outer,
            shadows_process: self.outer_shadows_process,
            shadows_undefined: self.outer_shadows_undefined,
            outer_shadows_process: self.outer_shadows_process,
            outer_shadows_undefined: self.outer_shadows_undefined,
        }
    }

    pub(in crate::integration_tests::test_config) fn shadows(&self, name: &str) -> bool {
        self.local.contains_key(name)
            || self.outer.contains_key(name)
            || (name == "process" && self.shadows_process)
            || (name == "undefined" && self.shadows_undefined)
    }
}

fn builtin_shadowed(
    functions: &FnMap<'_>,
    imports: &BTreeMap<String, ImportBinding>,
    name: &str,
) -> bool {
    functions.contains_key(name)
        || imports.get(name).is_some_and(|binding| {
            !(name == "process"
                && matches!(binding.source.as_str(), "node:process" | "process")
                && matches!(binding.imported.as_str(), "default" | "*"))
        })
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
