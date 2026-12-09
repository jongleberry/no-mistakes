use crate::embedded::walk::resolve::for_each_bound_name;
use oxc_ast::ast::{Class, ClassType, Statement, VariableDeclarationKind};

pub(super) fn declaration_names<'a: 'b, 'b>(
    statements: impl Iterator<Item = &'b Statement<'a>>,
) -> Vec<String> {
    let mut names = Vec::new();
    for statement in statements {
        match statement {
            Statement::FunctionDeclaration(function) => {
                if let Some(id) = &function.id {
                    names.push(id.name.to_string());
                }
            }
            Statement::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    names.push(id.name.to_string());
                }
            }
            Statement::VariableDeclaration(declaration)
                if matches!(
                    declaration.kind,
                    VariableDeclarationKind::Let | VariableDeclarationKind::Const
                ) =>
            {
                for declarator in &declaration.declarations {
                    for_each_bound_name(&declarator.id, &mut |name| names.push(name.to_owned()));
                }
            }
            _ => {}
        }
    }
    names
}

pub(super) fn static_block_names(block: &oxc_ast::ast::StaticBlock<'_>) -> Vec<String> {
    let mut names = super::hoisted_names(&block.body)
        .into_keys()
        .collect::<Vec<_>>();
    names.extend(declaration_names(block.body.iter()));
    names
}

pub(super) fn class_binding_names(class: &Class<'_>) -> Vec<String> {
    if class.r#type != ClassType::ClassExpression {
        return Vec::new();
    }
    class
        .id
        .as_ref()
        .map_or_else(Vec::new, |id| vec![id.name.to_string()])
}
