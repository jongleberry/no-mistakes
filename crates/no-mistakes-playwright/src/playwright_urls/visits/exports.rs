use super::{awaited, Target};
use oxc_ast::ast::{
    Argument, BindingPattern, Class, ClassElement, Declaration, Expression, Function,
    MethodDefinitionKind, Program, PropertyKey, Statement,
};

/// Only publish a literal navigation on the supplied page. In particular,
/// a nested function, a branch or a different receiver proves nothing.
fn destination(function: &Function<'_>, field: Option<&str>) -> Option<String> {
    if function.generator || function.params.rest.is_some() {
        return None;
    }
    let [statement] = function.body.as_ref()?.statements.as_slice() else {
        return None;
    };
    let call = awaited(statement)?;
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    if member.optional || member.property.name != "goto" {
        return None;
    }
    match (&member.object, field) {
        (Expression::Identifier(receiver), None) => {
            let BindingPattern::BindingIdentifier(page) = &function.params.items.first()?.pattern
            else {
                return None;
            };
            if receiver.name != page.name {
                return None;
            }
        }
        (Expression::StaticMemberExpression(receiver), Some(name))
            if matches!(receiver.object, Expression::ThisExpression(_))
                && !receiver.optional
                && receiver.property.name == name => {}
        _ => return None,
    }
    let Argument::StringLiteral(url) = call.arguments.first()? else {
        return None;
    };
    Some(crate::ast::js_literal(url).into_owned())
}

fn page_field<'a>(class: &'a Class<'a>) -> Option<&'a str> {
    if class.heritage.is_some() || !class.decorators.is_empty() {
        return None;
    }
    let mut field = None;
    for item in &class.body.body {
        let ClassElement::MethodDefinition(method) = item else {
            return None;
        };
        if method.key.is_computed() || !method.decorators.is_empty() {
            return None;
        }
        if method.kind == MethodDefinitionKind::Constructor {
            if !method.value.body.as_ref()?.statements.is_empty() {
                return None;
            }
            let param = method.value.params.items.first()?;
            if param.accessibility.is_none() && !param.readonly {
                return None;
            }
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                return None;
            };
            field = Some(id.name.as_str());
        }
    }
    field
}

pub fn targets(program: &Program<'_>) -> Vec<Target> {
    let mut found = Vec::new();
    for statement in &program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        match &export.declaration {
            Declaration::FunctionDeclaration(function) => {
                let Some(name) = &function.id else { continue };
                if let Some(url) = destination(function, None) {
                    found.push(Target {
                        export: name.name.to_string(),
                        method: None,
                        url,
                    });
                }
            }
            Declaration::ClassDeclaration(class) => {
                let Some(name) = &class.id else { continue };
                let Some(field) = page_field(class) else {
                    continue;
                };
                for item in &class.body.body {
                    let ClassElement::MethodDefinition(method) = item else {
                        continue;
                    };
                    if method.r#static || method.kind != MethodDefinitionKind::Method {
                        continue;
                    }
                    let PropertyKey::StaticIdentifier(key) = &method.key else {
                        continue;
                    };
                    if let Some(url) = destination(&method.value, Some(field)) {
                        found.push(Target {
                            export: name.name.to_string(),
                            method: Some(key.name.to_string()),
                            url,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    found
}
