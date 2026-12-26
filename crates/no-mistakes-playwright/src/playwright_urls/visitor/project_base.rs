use crate::playwright_urls::callee;
use oxc_ast::ast::{CallExpression, Program};

#[derive(Clone)]
pub(super) enum ProjectPage {
    Destructured(String),
    Fixtures(String),
}

impl ProjectPage {
    pub(super) fn opens(&self, call: &CallExpression<'_>) -> bool {
        let Some(parts) = crate::ast::expression_path(&call.callee) else {
            return false;
        };
        match self {
            Self::Destructured(page) => parts.len() == 2 && parts[0] == *page,
            Self::Fixtures(fixtures) => {
                parts.len() == 3 && parts[0] == *fixtures && parts[1] == "page"
            }
        }
    }
}

pub(super) fn bound_page(
    call: &CallExpression<'_>,
    bindings: &[String],
    index: usize,
) -> Option<ProjectPage> {
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    use oxc_ast::ast::{Argument, BindingPattern};
    if !project_test(call, bindings) {
        return None;
    }
    let params = match call.arguments.get(index)? {
        Argument::ArrowFunctionExpression(arrow) => &arrow.params,
        Argument::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    match &params.items.first()?.pattern {
        BindingPattern::BindingIdentifier(id) => Some(ProjectPage::Fixtures(id.name.to_string())),
        BindingPattern::ObjectPattern(object) => object.properties.iter().find_map(|prop| {
            let BindingPattern::BindingIdentifier(local) = &prop.value else {
                return None;
            };
            (static_property_key_name(&prop.key).as_deref() == Some("page"))
                .then(|| ProjectPage::Destructured(local.name.to_string()))
        }),
        _ => None,
    }
}

// File-local coverage cannot see fixtures supplied by another module. Only
// trust the project base for a test binding supplied by Playwright itself.
pub(super) fn test_bindings(program: &Program<'_>) -> Vec<String> {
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
                    bindings.push(spec.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                    bindings.push(spec.local.name.to_string());
                }
                _ => {}
            }
        }
    }
    bindings
}

pub(super) fn project_test(call: &CallExpression<'_>, bindings: &[String]) -> bool {
    crate::ast::expression_path(&call.callee)
        .is_some_and(|path| path.first().is_some_and(|name| bindings.contains(name)))
}

pub(super) fn may_override_base(call: &CallExpression<'_>, bindings: &[String]) -> bool {
    use callee::callee_is_member_named;
    use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
    use oxc_ast::ast::{Argument, ObjectPropertyKind};

    if ["newPage", "newContext", "launchPersistentContext"]
        .iter()
        .any(|name| callee_is_member_named(&call.callee, name))
    {
        return true;
    }
    if !callee_is_member_named(&call.callee, "use")
        && !callee_is_member_named(&call.callee, "extend")
    {
        return false;
    }
    if !project_test(call, bindings) {
        return false;
    }
    let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
        return true;
    };
    options.properties.iter().any(|entry| match entry {
        ObjectPropertyKind::ObjectProperty(property) => {
            static_property_key_name(&property.key).is_none_or(|name| name == "baseURL")
        }
        _ => true,
    })
}
