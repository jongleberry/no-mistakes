use crate::playwright_urls::callee;
use oxc_ast::ast::{CallExpression, Expression, Program};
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
    bindings: &[SymbolId],
    scope: &Scoping,
    index: usize,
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
    let receiver = stable_symbol(test, scope)?;
    if !bindings.contains(&receiver) {
        return None;
    }
    let params = match call.arguments.get(index)? {
        Argument::ArrowFunctionExpression(arrow) => &arrow.params,
        Argument::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    match &params.items.first()?.pattern {
        BindingPattern::BindingIdentifier(id) => id.symbol_id.get().map(ProjectPage::Fixtures),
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

// File-local coverage cannot see fixtures supplied by another module. Only
// trust the project base for a test binding supplied by Playwright itself.
pub(super) fn test_bindings(program: &Program<'_>) -> Vec<SymbolId> {
    use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};

    let mut bindings = Vec::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.source.value != "@playwright/test" && import.source.value != "playwright/test" {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if crate::ast::module_export_name(&spec.imported) == "test" =>
                {
                    bindings.extend(spec.local.symbol_id.get());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                    bindings.extend(spec.local.symbol_id.get());
                }
                _ => {}
            }
        }
    }
    bindings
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
    bindings: &[SymbolId],
    scope: &Scoping,
) -> bool {
    let mut receiver = call.callee.get_inner_expression();
    while let Expression::StaticMemberExpression(member) = receiver {
        receiver = member.object.get_inner_expression();
    }
    stable_symbol(receiver, scope).is_some_and(|id| bindings.contains(&id))
}

pub(super) fn may_override_base(
    call: &CallExpression<'_>,
    bindings: &[SymbolId],
    scope: &Scoping,
) -> bool {
    use callee::callee_is_member_named;
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    use oxc_ast::ast::{Argument, ObjectPropertyKind};

    if !callee_is_member_named(&call.callee, "use")
        && !callee_is_member_named(&call.callee, "extend")
    {
        return false;
    }
    if !project_test(call, bindings, scope) {
        return false;
    }
    let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
        return true;
    };
    options.properties.iter().any(|entry| match entry {
        ObjectPropertyKind::ObjectProperty(property) => static_property_key_name(&property.key)
            .as_deref()
            .is_none_or(crate::playwright_urls::overrides_project_page),
        _ => true,
    })
}
