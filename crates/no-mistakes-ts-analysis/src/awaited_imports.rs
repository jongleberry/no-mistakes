//! Fixed module loads whose named exports are bound directly by destructuring.
use no_mistakes_ts_facts::{ast::property_key_name, extract::static_import_specifier};
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Expression, VariableDeclaration, VariableDeclarationKind,
    VariableDeclarator,
};

pub fn for_each_binding(
    declaration: &VariableDeclaration<'_>,
    mut visit: impl FnMut(&str, &str, &BindingIdentifier<'_>),
) {
    if declaration.kind != VariableDeclarationKind::Const {
        return;
    }
    for decl in &declaration.declarations {
        visit_declarator(decl, &mut visit);
    }
}

pub(crate) fn visit_declarator(
    decl: &VariableDeclarator<'_>,
    mut visit: impl FnMut(&str, &str, &BindingIdentifier<'_>),
) {
    let BindingPattern::ObjectPattern(object) = &decl.id else {
        return;
    };
    let Some(source) = decl.init.as_ref().and_then(awaited_module) else {
        return;
    };
    for property in &object.properties {
        if let BindingPattern::BindingIdentifier(local) = &property.value {
            if let Some(name) = property_key_name(&property.key) {
                visit(&source, &name, local);
            }
        }
    }
}

fn awaited_module(init: &Expression<'_>) -> Option<String> {
    let Expression::AwaitExpression(wait) = init.get_inner_expression() else {
        return None;
    };
    let Expression::ImportExpression(import) = wait.argument.get_inner_expression() else {
        return None;
    };
    static_import_specifier(&import.source)
}
