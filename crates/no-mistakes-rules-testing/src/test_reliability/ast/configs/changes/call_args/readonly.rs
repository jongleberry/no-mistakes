use super::super::super::super::Collector;
use super::super::super::member_path::MemberPath;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};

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
    "keys",
    "getOwnPropertyNames",
    "getOwnPropertySymbols",
    "is",
    "isExtensible",
    "isFrozen",
    "isSealed",
];

const READONLY_REFLECT_METHODS: &[&str] = &["ownKeys", "isExtensible"];

const CONFIG_FACTORY_NAMES: &[&str] = &[
    "defineConfig",
    "defineProject",
    "mergeConfig",
    "defineVitestConfig",
    "defineWorkersConfig",
    "getViteConfig",
];

pub(in super::super::super) fn is_commonjs_escaped_member(path: &MemberPath<'_>) -> bool {
    !matches!(
        path.direct_property(),
        Some("retries" | "retry" | "mode" | "workers" | "fullyParallel")
    )
}

pub(in super::super::super) fn is_readonly_condition_parent(
    parent: AstKind<'_>,
    span: Span,
) -> bool {
    match parent {
        AstKind::UnaryExpression(u) => matches!(
            u.operator,
            UnaryOperator::LogicalNot | UnaryOperator::Typeof | UnaryOperator::Void
        ),
        AstKind::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
            ) || (b.operator == BinaryOperator::In && b.right.span() == span)
        }
        AstKind::IfStatement(s) => s.test.span() == span,
        AstKind::ConditionalExpression(c) => c.test.span() == span,
        AstKind::WhileStatement(s) => s.test.span() == span,
        AstKind::DoWhileStatement(s) => s.test.span() == span,
        AstKind::ForStatement(s) => s.test.as_ref().is_some_and(|t| t.span() == span),
        AstKind::SwitchStatement(s) => s.discriminant.span() == span,
        _ => false,
    }
}

fn is_readonly_global_method(object: &str, name: &str, allow_console: bool) -> bool {
    match object {
        "Object" => READONLY_OBJECT_METHODS.contains(&name),
        "Reflect" => READONLY_REFLECT_METHODS.contains(&name),
        "Array" => name == "isArray",
        "console" => allow_console,
        _ => false,
    }
}

fn is_plain_assign_target(expr: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expr),
        Expression::ObjectExpression(obj)
            if obj.properties.iter().all(|entry| {
                matches!(
                    entry,
                    ObjectPropertyKind::ObjectProperty(prop)
                        if property_key_name(&prop.key).is_some_and(|k| k != "__proto__")
                )
            })
    )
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

    fn unbound_object_method<'a>(&self, callee: &'a Expression<'a>) -> Option<(&'a str, &'a str)> {
        let member = unwrap_ts_wrappers(callee).as_member_expression()?;
        let Expression::Identifier(object) = unwrap_ts_wrappers(member.object()) else {
            return None;
        };
        if self.bindings.symbol(object).is_some() {
            return None;
        }
        let name = member.static_property_name()?.as_str()?;
        Some((object.name.as_str(), name))
    }

    fn is_global_readonly_callee(&self, callee: &Expression<'_>, allow_console: bool) -> bool {
        let callee = unwrap_ts_wrappers(callee);
        if let Expression::Identifier(id) = callee {
            return self.bindings.symbol(id).is_none() && id.name == "Boolean";
        }
        self.unbound_object_method(callee)
            .is_some_and(|(object, name)| is_readonly_global_method(object, name, allow_console))
    }

    pub(super) fn is_object_passthrough(
        &self,
        call: &'ast CallExpression<'ast>,
        arg_index: usize,
    ) -> bool {
        let Some(("Object", name)) = self.unbound_object_method(&call.callee) else {
            return false;
        };
        (name == "freeze" && arg_index == 0)
            || (name == "assign"
                && arg_index > 0
                && call
                    .arguments
                    .first()
                    .and_then(Argument::as_expression)
                    .is_some_and(is_plain_assign_target))
    }

    /// Whether `call` is an unbound `Object.*` or `Reflect.*` mutator with the
    /// value at `span` as its target argument.
    pub(in super::super::super) fn mutates_first_arg(
        &self,
        call: &CallExpression<'ast>,
        span: Span,
    ) -> bool {
        let Some((object, name)) = self.unbound_object_method(&call.callee) else {
            return false;
        };
        let matched = matches!(
            (object, name),
            (
                "Object",
                "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf"
            ) | (
                "Reflect",
                "set" | "defineProperty" | "deleteProperty" | "setPrototypeOf"
            )
        );
        matched && call.arguments.first().is_some_and(|t| t.span() == span)
    }

    pub(in super::super::super) fn is_readonly_call(
        &self,
        call: &'ast CallExpression<'ast>,
        allow_console: bool,
    ) -> bool {
        self.is_test_call(call)
            || self
                .bindings
                .call(&call.callee)
                .is_some_and(|(_, members)| {
                    !members
                        .last()
                        .is_some_and(|name| CONFIG_FACTORY_NAMES.contains(name))
                })
            || self.is_global_readonly_callee(&call.callee, allow_console)
    }
}
