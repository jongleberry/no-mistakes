use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Class, ClassElement, Expression, MethodDefinitionKind,
    PropertyKey, Statement,
};
use std::collections::HashSet;

/// Prove one constructor write from the supplied page. Reject field
/// initializers and assignments that can mask the requested method.
pub(super) fn page_field<'a>(class: &'a Class<'a>, target: &str) -> Option<&'a str> {
    if class.heritage.is_some() || !class.decorators.is_empty() {
        return None;
    }
    let mut field = None;
    let mut written = HashSet::new();
    let mut methods = HashSet::new();
    for item in &class.body.body {
        match item {
            ClassElement::PropertyDefinition(property) if property.decorators.is_empty() => {
                let PropertyKey::StaticIdentifier(key) = &property.key else {
                    return None;
                };
                if !property.r#static && !property.declare && key.name == target {
                    return None;
                }
                if let Some(value) = &property.value {
                    if !value.is_literal() || !written.insert(key.name.as_str()) {
                        return None;
                    }
                }
            }
            ClassElement::MethodDefinition(method) if method.decorators.is_empty() => {
                let PropertyKey::StaticIdentifier(key) = &method.key else {
                    return None;
                };
                if method.r#static {
                    continue;
                }
                if !methods.insert(key.name.as_str()) {
                    return None;
                }
                if method.kind == MethodDefinitionKind::Method {
                    continue;
                }
                if method.kind != MethodDefinitionKind::Constructor {
                    return None;
                }
                let (param, extras) = method.value.params.items.split_first()?;
                if !extras.iter().all(harmless_parameter) {
                    return None;
                }
                let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                    return None;
                };
                if param.accessibility.is_some() || param.readonly {
                    written.insert(id.name.as_str());
                    field = Some(id.name.as_str());
                }
                for statement in &method.value.body.as_ref()?.statements {
                    let Statement::ExpressionStatement(expr) = statement else {
                        return None;
                    };
                    let Expression::AssignmentExpression(assign) = &expr.expression else {
                        return None;
                    };
                    let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
                        return None;
                    };
                    let name = member.property.name.as_str();
                    if !assign.operator.is_assign()
                        || !matches!(member.object, Expression::ThisExpression(_))
                        || !written.insert(name)
                    {
                        return None;
                    }
                    match &assign.right {
                        Expression::Identifier(arg) if arg.name == id.name => field = Some(name),
                        Expression::CallExpression(call)
                            if matches!(&call.callee, Expression::StaticMemberExpression(m)
                            if matches!(&m.object, Expression::Identifier(arg) if arg.name == id.name)
                            && crate::test_flow::LOCATORS.contains(&m.property.name.as_str()))
                                && call.arguments.iter().all(|arg| {
                                    arg.as_expression().is_some_and(Expression::is_literal)
                                }) => {}
                        value if value.is_literal() => {}
                        _ => return None,
                    }
                }
            }
            _ => return None,
        }
    }
    if written.contains(target) {
        return None;
    }
    field
}

// An extra ordinary parameter is local to the constructor. A parameter
// property writes the instance and a nonliteral default could replace page.
fn harmless_parameter(param: &oxc_ast::ast::FormalParameter<'_>) -> bool {
    matches!(param.pattern, BindingPattern::BindingIdentifier(_))
        && param.accessibility.is_none()
        && !param.readonly
        && param.decorators.is_empty()
        && param
            .initializer
            .as_deref()
            .is_none_or(Expression::is_literal)
}
