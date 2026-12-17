use oxc_ast::ast::{ArrayPatternElement, BindingPattern, Declaration, Program, Statement};

pub(super) fn binds_reflect(program: &Program<'_>) -> bool {
    program.body.iter().any(|statement| match statement {
        Statement::ImportDeclaration(import) => import
            .specifiers
            .iter()
            .flatten()
            .any(|specifier| specifier.local().name == "Reflect"),
        Statement::FunctionDeclaration(function) => {
            function.id.as_ref().is_some_and(|id| id.name == "Reflect")
        }
        Statement::ClassDeclaration(class) => {
            class.id.as_ref().is_some_and(|id| id.name == "Reflect")
        }
        Statement::VariableDeclaration(declaration) => declaration
            .declarations
            .iter()
            .any(|declarator| pattern_binds_reflect(&declarator.id)),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(declaration) => declaration
                .declarations
                .iter()
                .any(|declarator| pattern_binds_reflect(&declarator.id)),
            Declaration::FunctionDeclaration(function) => {
                function.id.as_ref().is_some_and(|id| id.name == "Reflect")
            }
            Declaration::ClassDeclaration(class) => {
                class.id.as_ref().is_some_and(|id| id.name == "Reflect")
            }
            _ => false,
        },
        _ => false,
    })
}

fn object_binds_reflect(object: &oxc_ast::ast::ObjectPattern<'_>) -> bool {
    object
        .properties
        .iter()
        .any(|property| pattern_binds_reflect(&property.value))
        || object
            .rest
            .as_ref()
            .is_some_and(|rest| pattern_binds_reflect(&rest.argument))
}

fn array_binds_reflect(array: &oxc_ast::ast::ArrayPattern<'_>) -> bool {
    array.elements.iter().any(array_element_binds_reflect)
        || array
            .rest
            .as_ref()
            .is_some_and(|rest| pattern_binds_reflect(&rest.argument))
}

fn pattern_binds_reflect(pattern: &oxc_ast::ast::BindingPattern<'_>) -> bool {
    match pattern {
        BindingPattern::BindingIdentifier(id) => id.name == "Reflect",
        BindingPattern::ObjectPattern(object) => object_binds_reflect(object),
        BindingPattern::ArrayPattern(array) => array_binds_reflect(array),
        BindingPattern::AssignmentPattern(assignment) => pattern_binds_reflect(&assignment.left),
    }
}

fn array_element_binds_reflect(element: &ArrayPatternElement<'_>) -> bool {
    use ArrayPatternElement as Element;
    match element {
        Element::BindingIdentifier(id) => id.name == "Reflect",
        Element::ObjectPattern(object) => object_binds_reflect(object),
        Element::ArrayPattern(array) => array_binds_reflect(array),
        Element::AssignmentPattern(assignment) => pattern_binds_reflect(&assignment.left),
        Element::Elision(_) => false,
    }
}
