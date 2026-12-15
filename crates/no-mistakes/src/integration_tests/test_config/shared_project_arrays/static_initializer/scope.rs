use super::super::{ExprMap, FnMap, ImportBinding};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(in crate::integration_tests::test_config) struct Scope<'s, 'a> {
    pub(in crate::integration_tests::test_config) local: &'s ExprMap<'a>,
    pub(in crate::integration_tests::test_config) outer: &'s ExprMap<'a>,
    local_shadowed: Option<&'s BTreeSet<&'a str>>,
    outer_reassigned: Option<&'s BTreeSet<String>>,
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
            local_shadowed: None,
            outer_reassigned: None,
            outer_shadows_process: false,
            outer_shadows_undefined: false,
        }
    }

    pub(in crate::integration_tests::test_config) fn from_context(
        local: &'s ExprMap<'a>,
        outer: &'s ExprMap<'a>,
        functions: &FnMap<'_>,
        imports: &BTreeMap<String, ImportBinding>,
        reassigned: &'s BTreeSet<String>,
    ) -> Self {
        Self {
            local,
            outer,
            local_shadowed: None,
            outer_reassigned: Some(reassigned),
            outer_shadows_process: builtin_shadowed(functions, imports, "process"),
            outer_shadows_undefined: builtin_shadowed(functions, imports, "undefined"),
        }
    }

    pub(in crate::integration_tests::test_config) fn nested(
        local: &'s ExprMap<'a>,
        empty_outer: &'s ExprMap<'a>,
    ) -> Self {
        Self {
            local,
            outer: empty_outer,
            local_shadowed: None,
            outer_reassigned: None,
            outer_shadows_process: true,
            outer_shadows_undefined: true,
        }
    }

    pub(in crate::integration_tests::test_config) fn with_local_shadowed(
        mut self,
        local_shadowed: &'s BTreeSet<&'a str>,
    ) -> Self {
        self.local_shadowed = Some(local_shadowed);
        self
    }

    pub(in crate::integration_tests::test_config) fn in_outer(
        self,
        empty: &'s ExprMap<'a>,
    ) -> Self {
        Self {
            local: empty,
            outer: self.outer,
            local_shadowed: None,
            outer_reassigned: self.outer_reassigned,
            outer_shadows_process: self.outer_shadows_process,
            outer_shadows_undefined: self.outer_shadows_undefined,
        }
    }

    pub(super) fn is_locally_shadowed(&self, name: &str) -> bool {
        self.local_shadowed.is_some_and(|set| set.contains(name))
    }

    pub(super) fn is_outer_reassigned(&self, name: &str) -> bool {
        self.outer_reassigned.is_some_and(|set| set.contains(name))
    }

    pub(super) fn outer_shadows_process(&self) -> bool {
        self.outer_shadows_process
    }

    pub(super) fn outer_shadows_undefined(&self) -> bool {
        self.outer_shadows_undefined
    }

    pub(in crate::integration_tests::test_config) fn shadows(&self, name: &str) -> bool {
        self.local.contains_key(name)
            || self.is_locally_shadowed(name)
            || self.outer.contains_key(name)
            || self.is_outer_reassigned(name)
            || (name == "process" && self.outer_shadows_process)
            || (name == "undefined" && self.outer_shadows_undefined)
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
