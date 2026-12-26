use super::super::super::super::{bindings::Runner, Collector};
use super::super::super::member_path::MemberPath;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

const READONLY_GLOBAL_FNS: &[&str] = &[
    "Boolean",
    "Number",
    "String",
    "BigInt",
    "Symbol",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
];

const READONLY_OBJECT_METHODS: &[&str] = &[
    "freeze",
    "seal",
    "preventExtensions",
    "keys",
    "values",
    "entries",
    "getOwnPropertyNames",
    "getOwnPropertySymbols",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
    "getPrototypeOf",
    "is",
    "isExtensible",
    "isFrozen",
    "isSealed",
    "hasOwn",
    "fromEntries",
];

const READONLY_REFLECT_METHODS: &[&str] = &[
    "get",
    "has",
    "ownKeys",
    "getOwnPropertyDescriptor",
    "getPrototypeOf",
    "isExtensible",
];

pub(super) fn is_escaped_member(path: &MemberPath<'_>) -> bool {
    !path.has_member() || matches!(path.first_property(), Some("test" | "use" | "projects"))
}

fn is_readonly_global_method(object: &str, name: &str, arg_index: usize) -> bool {
    match object {
        "Object" => (name == "assign" && arg_index > 0) || READONLY_OBJECT_METHODS.contains(&name),
        "Reflect" => READONLY_REFLECT_METHODS.contains(&name),
        "Array" => matches!(name, "isArray" | "from"),
        "JSON" => name == "stringify",
        "console" => true,
        _ => false,
    }
}

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super) fn is_definitely_primitive(&self, expr: &Expression<'_>) -> bool {
        match unwrap_ts_wrappers(expr) {
            Expression::BooleanLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::UnaryExpression(_)
            | Expression::BinaryExpression(_) => true,
            Expression::CallExpression(call) => matches!(
                unwrap_ts_wrappers(&call.callee),
                Expression::Identifier(id)
                    if self.bindings.symbol(id).is_none()
                        && READONLY_GLOBAL_FNS.contains(&id.name.as_str())
            ),
            _ => false,
        }
    }

    fn is_global_readonly_callee(&self, callee: &Expression<'_>, arg_index: usize) -> bool {
        let callee = unwrap_ts_wrappers(callee);
        if let Expression::Identifier(id) = callee {
            let name = id.name.as_str();
            return self.bindings.symbol(id).is_none()
                && (READONLY_GLOBAL_FNS.contains(&name) || name == "structuredClone");
        }
        let Some(member) = callee.as_member_expression() else {
            return false;
        };
        let Expression::Identifier(object) = unwrap_ts_wrappers(member.object()) else {
            return false;
        };
        self.bindings.symbol(object).is_none()
            && member
                .static_property_name()
                .and_then(|n| n.as_str())
                .is_some_and(|name| {
                    is_readonly_global_method(object.name.as_str(), name, arg_index)
                })
    }

    pub(super) fn is_readonly_call(
        &self,
        call: &'ast CallExpression<'ast>,
        arg_index: usize,
    ) -> bool {
        self.bindings.call(&call.callee).is_some()
            || self.is_test_call(call)
            || self.merged_arguments(call, Runner::Playwright).is_some()
            || self.merged_arguments(call, Runner::Vitest).is_some()
            || self.is_global_readonly_callee(&call.callee, arg_index)
    }
}
