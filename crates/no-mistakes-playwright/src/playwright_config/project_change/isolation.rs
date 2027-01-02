use oxc_ast::ast::{
    Expression, ImportDeclarationSpecifier, ObjectExpression, ObjectPropertyKind, Program,
    Statement,
};

// Both the export call and literal project entries are at module scope.
pub(super) fn imported(program: &Program<'_>, value: &Expression<'_>, name: &str) -> bool {
    let Expression::Identifier(id) = value.get_inner_expression() else {
        return false;
    };
    program.body.iter().any(|statement| {
        let Statement::ImportDeclaration(import) = statement else {
            return false;
        };
        !import.import_kind.is_type()
            && matches!(crate::ast::js_literal(&import.source).as_ref(), "@playwright/test" | "playwright/test")
            && import.specifiers.iter().flatten().any(|specifier| {
                matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if !spec.import_kind.is_type() && spec.local.name == id.name && spec.imported.name() == name)
            })
    })
}

// A shared accessor or method can read an unlisted project through
// this.projects. Only inspect the root keys, since shared values such as
// timeouts can reference module constants without observing the projects.
pub(super) fn plain_root(root: &ObjectExpression<'_>) -> bool {
    root.properties.iter().all(|item| {
        matches!(item, ObjectPropertyKind::ObjectProperty(property)
            if !property.key.is_computed())
    })
}

fn device(program: &Program<'_>, value: &Expression<'_>) -> bool {
    matches!(value.get_inner_expression(), Expression::ComputedMemberExpression(member)
        if imported(program, &member.object, "devices")
            && matches!(member.expression.get_inner_expression(), Expression::StringLiteral(_)))
}

// Accept only data whose evaluation cannot run arbitrary code. Even an
// unchanged expression in the edited object could mutate a shared option.
// Project-specific selectors also prevent us from inferring old ownership
// from the checkout's discovered targets.
pub(super) fn passive(program: &Program<'_>, object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().all(|item| {
        let property = match item {
            ObjectPropertyKind::ObjectProperty(property) => property,
            ObjectPropertyKind::SpreadProperty(spread) => return device(program, &spread.argument),
            ObjectPropertyKind::MethodProperty(_) => return false,
        };
        !property.key.is_computed()
            && matches!(crate::ast::property_key_name(&property.key).as_deref(),
                Some(key) if !matches!(key, "testDir" | "testMatch" | "testIgnore" | "__proto__"))
            && data(program, &property.value)
    })
}

fn data(program: &Program<'_>, value: &Expression<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::BooleanLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::ObjectExpression(object) => passive(program, object),
        Expression::ArrayExpression(array) => array.elements.iter().all(|item| {
            item.as_expression()
                .is_some_and(|value| data(program, value))
        }),
        _ => device(program, value),
    }
}
