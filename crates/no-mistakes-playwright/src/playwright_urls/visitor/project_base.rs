use super::bindings::Receivers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

#[derive(Clone)]
pub(super) enum ProjectPage {
    Destructured(SymbolId),
    Fixtures(SymbolId),
}

impl ProjectPage {
    pub(super) fn opens(&self, call: &CallExpression<'_>, scope: &oxc_semantic::Scoping) -> bool {
        let Expression::StaticMemberExpression(method) = call.callee.get_inner_expression() else {
            return false;
        };
        let (expected, receiver) = match (self, method.object.get_inner_expression()) {
            (Self::Destructured(page), value) => (*page, value),
            (Self::Fixtures(fixtures), Expression::StaticMemberExpression(member))
                if member.property.name == "page" =>
            {
                (*fixtures, member.object.get_inner_expression())
            }
            _ => return false,
        };
        stable_symbol(receiver, scope) == Some(expected)
    }
}

pub(super) fn bound_page(
    call: &CallExpression<'_>,
    bindings: &Receivers,
    scope: &Scoping,
    index: usize,
    writes: &super::fixture_writes::Writes,
) -> Option<ProjectPage> {
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    use oxc_ast::ast::{Argument, BindingPattern};
    // Only registrations and hooks receive fixture arguments. A nested
    // step receives TestStepInfo and can still capture an outer page.
    let test = match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member)
            if crate::test_calls::is_fixture_modifier(member.property.name.as_str()) =>
        {
            &member.object
        }
        callee => callee,
    };
    if !bindings.matches(test.get_inner_expression(), scope) {
        return None;
    }
    let params = match call.arguments.get(index)? {
        Argument::ArrowFunctionExpression(arrow) => &arrow.params,
        Argument::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    match &params.items.first()?.pattern {
        BindingPattern::BindingIdentifier(id) => id
            .symbol_id
            .get()
            .filter(|id| !writes.contains(id))
            .map(ProjectPage::Fixtures),
        BindingPattern::ObjectPattern(object) => object.properties.iter().find_map(|prop| {
            let BindingPattern::BindingIdentifier(local) = &prop.value else {
                return None;
            };
            if static_property_key_name(&prop.key).as_deref() != Some("page") {
                return None;
            }
            local.symbol_id.get().map(ProjectPage::Destructured)
        }),
        _ => None,
    }
}

pub(super) fn stable_symbol(value: &Expression<'_>, scope: &Scoping) -> Option<SymbolId> {
    let Expression::Identifier(id) = value.get_inner_expression() else {
        return None;
    };
    let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
    (!scope.symbol_is_mutated(symbol)).then_some(symbol)
}

pub(super) fn project_test(
    call: &CallExpression<'_>,
    bindings: &Receivers,
    scope: &Scoping,
) -> bool {
    let mut receiver = call.callee.get_inner_expression();
    while let Some(member) = receiver.as_member_expression() {
        if bindings.matches(receiver, scope) {
            return true;
        }
        receiver = member.object().get_inner_expression();
    }
    if let Expression::CallExpression(extension) = receiver {
        return option_method(extension) == Some("extend")
            && project_test(extension, bindings, scope);
    }
    bindings.matches(receiver, scope)
}

pub(super) fn option_method<'a>(call: &'a CallExpression<'_>) -> Option<&'a str> {
    call.callee
        .get_inner_expression()
        .as_member_expression()?
        .static_property_name()?
        .as_str()
}

pub(super) fn may_override_base(
    call: &CallExpression<'_>,
    bindings: &Receivers,
    scope: &Scoping,
) -> bool {
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    use oxc_ast::ast::{Argument, ObjectPropertyKind};

    let known = project_test(call, bindings, scope);
    let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
        return known;
    };
    if !known {
        let Some(method) = call.callee.get_inner_expression().as_member_expression() else {
            return false;
        };
        if !bindings.imported_receiver(method.object(), scope) {
            return false;
        }
        // A handler, generic options or a spread alone does not identify a suite.
        return options.properties.iter().any(|entry| matches!(entry,
            ObjectPropertyKind::ObjectProperty(property) if static_property_key_name(&property.key)
                .as_deref().is_some_and(crate::playwright_urls::overrides_project_page)
        ));
    }
    options.properties.iter().any(|entry| match entry {
        ObjectPropertyKind::ObjectProperty(property) => static_property_key_name(&property.key)
            .as_deref()
            .is_none_or(crate::playwright_urls::overrides_project_page),
        _ => true,
    })
}

pub(super) fn derived_test(
    value: &Expression<'_>,
    bindings: &Receivers,
    scope: &Scoping,
    inherit: bool,
) -> bool {
    let mut value = value;
    while let Expression::CallExpression(call) = value {
        if option_method(call) != Some("extend")
            || (inherit && may_override_base(call, bindings, scope))
        {
            return false;
        }
        let Some(member) = call.callee.get_inner_expression().as_member_expression() else {
            return false;
        };
        value = member.object().get_inner_expression();
    }
    bindings.matches(value, scope)
}
