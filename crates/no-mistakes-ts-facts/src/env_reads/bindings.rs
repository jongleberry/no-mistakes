use oxc_ast::{
    ast::{Argument, BindingPattern, Expression, IdentifierReference, PropertyKey},
    AstKind,
};
use oxc_semantic::Semantic;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ProcessBinding {
    Process,
    Env,
}

pub(super) fn process_binding(
    semantic: &Semantic<'_>,
    ident: &IdentifierReference<'_>,
) -> Option<ProcessBinding> {
    let symbol = ident
        .reference_id
        .get()
        .and_then(|reference| semantic.scoping().get_reference(reference).symbol_id());
    let Some(symbol) = symbol else {
        return (ident.name == "process").then_some(ProcessBinding::Process);
    };
    let declaration = semantic.scoping().symbol_declaration(symbol);
    match semantic.nodes().kind(declaration) {
        AstKind::ImportSpecifier(specifier) => {
            let imported = specifier.imported.name().as_str();
            let part = match imported {
                "process" => ProcessBinding::Process,
                "env" => ProcessBinding::Env,
                _ => return None,
            };
            import_is_process(semantic, declaration).then_some(part)
        }
        AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_) => {
            import_is_process(semantic, declaration).then_some(ProcessBinding::Process)
        }
        AstKind::VariableDeclarator(variable) => {
            if variable.init.as_ref().is_some_and(requires_process) {
                match &variable.id {
                    BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol) => {
                        Some(ProcessBinding::Process)
                    }
                    BindingPattern::ObjectPattern(pattern) => {
                        pattern.properties.iter().find_map(|property| {
                            let key = static_key(&property.key)?;
                            let part = match key {
                                "process" => ProcessBinding::Process,
                                "env" => ProcessBinding::Env,
                                _ => return None,
                            };
                            match &property.value {
                                BindingPattern::BindingIdentifier(id)
                                    if id.symbol_id.get() == Some(symbol) =>
                                {
                                    Some(part)
                                }
                                _ => None,
                            }
                        })
                    }
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

fn import_is_process(semantic: &Semantic<'_>, declaration: oxc_semantic::NodeId) -> bool {
    let AstKind::ImportDeclaration(import) = semantic.nodes().parent_kind(declaration) else {
        return false;
    };
    !import.import_kind.is_type()
        && import
            .source
            .value
            .as_str()
            .is_some_and(|source| matches!(source, "process" | "node:process"))
}

pub(super) fn requires_process(expression: &Expression<'_>) -> bool {
    let Expression::CallExpression(call) = expression.get_inner_expression() else {
        return false;
    };
    if !matches!(
        call.callee.get_inner_expression(),
        Expression::Identifier(ident) if ident.name == "require"
    ) {
        return false;
    }
    call.arguments
        .first()
        .and_then(Argument::as_expression)
        .is_some_and(|argument| {
            matches!(
                argument.get_inner_expression(),
                Expression::StringLiteral(source)
                    if source.value.as_str().is_some_and(|source| {
                        matches!(source, "process" | "node:process")
                    })
            )
        })
}

fn static_key<'a>(key: &'a PropertyKey<'a>) -> Option<&'a str> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.as_str()),
        PropertyKey::StaticStringLiteral(name) | PropertyKey::StringLiteral(name) => {
            name.value.as_str()
        }
        _ => None,
    }
}
