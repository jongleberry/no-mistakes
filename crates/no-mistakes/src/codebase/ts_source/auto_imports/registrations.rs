use oxc_ast::ast::{Argument, ExportDefaultDeclarationKind, Expression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use std::collections::BTreeSet;

pub(super) fn local_components(semantic: &Semantic<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for node in semantic.nodes().iter() {
        let AstKind::ExportDefaultDeclaration(export) = node.kind() else {
            continue;
        };
        let options = match &export.declaration {
            ExportDefaultDeclarationKind::ObjectExpression(object) => object,
            ExportDefaultDeclarationKind::CallExpression(call)
                if call.callee.is_specific_id("defineComponent") =>
            {
                let Some(Argument::ObjectExpression(object)) = call.arguments.first() else {
                    continue;
                };
                object
            }
            _ => continue,
        };
        for property in &options.properties {
            let ObjectPropertyKind::ObjectProperty(option) = property else {
                continue;
            };
            if !option.key.is_specific_static_name("components") {
                continue;
            }
            let Expression::ObjectExpression(components) = &option.value else {
                continue;
            };
            names.extend(components.properties.iter().filter_map(|entry| {
                let ObjectPropertyKind::ObjectProperty(component) = entry else {
                    return None;
                };
                Some(component.key.static_name()?.as_str()?.to_owned())
            }));
        }
    }
    names
}
