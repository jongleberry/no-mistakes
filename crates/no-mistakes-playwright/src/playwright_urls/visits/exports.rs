use super::{awaited, Target};
use oxc_ast::ast::{
    Argument, BindingPattern, ClassElement, Declaration, Expression, Function,
    MethodDefinitionKind, Program, PropertyKey, Statement,
};

/// Only publish a literal navigation on the supplied page. In particular,
/// a nested function, a branch or a different receiver proves nothing.
fn destination(function: &Function<'_>, field: Option<&str>) -> Option<String> {
    if function.generator || function.params.rest.is_some() {
        return None;
    }

    for statement in &function.body.as_ref()?.statements {
        if let Some(url) = literal(statement, function, field) {
            return Some(url);
        }
        // No branch, early exit or receiver write before the navigation.
        match statement {
            Statement::VariableDeclaration(vars)
                if vars.declarations.iter().all(|decl| {
                    matches!(decl.id, BindingPattern::BindingIdentifier(_))
                        && decl.init.as_ref().is_some_and(Expression::is_literal)
                }) => {}
            Statement::ExpressionStatement(expr) => {
                let call = match &expr.expression {
                    Expression::CallExpression(call) => call.as_ref(),
                    _ => awaited(statement)?,
                };
                if !simple_call(call, function, field) {
                    return None;
                }
            }
            _ => break,
        }
    }
    None
}

// A call on this could swap out the page before the visit. Only cross
// simple logging or page calls whose arguments cannot write the receiver.
fn simple_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    function: &Function<'_>,
    field: Option<&str>,
) -> bool {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    let Expression::Identifier(owner) = &member.object else {
        return false;
    };
    let page = field.is_none()
        && matches!(function.params.items.first().map(|p| &p.pattern),
        Some(BindingPattern::BindingIdentifier(id)) if id.name == owner.name);
    (owner.name == "console" || page)
        && call
            .arguments
            .iter()
            .all(|arg| arg.as_expression().is_some_and(Expression::is_literal))
}

fn literal(
    statement: &Statement<'_>,
    function: &Function<'_>,
    field: Option<&str>,
) -> Option<String> {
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

#[derive(Default)]
struct Navigation(bool);

impl<'a> oxc_ast_visit::Visit<'a> for Navigation {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if matches!(&call.callee, Expression::StaticMemberExpression(m) if m.property.name == "goto")
        {
            self.0 = true;
        } else {
            oxc_ast_visit::walk::walk_call_expression(self, call);
        }
    }
}

fn has_navigation(function: &Function<'_>) -> bool {
    use oxc_ast_visit::Visit;
    let mut navigation = Navigation::default();
    if let Some(body) = &function.body {
        navigation.visit_function_body(body);
    }
    navigation.0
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
                if has_navigation(function) {
                    found.push(Target {
                        export: name.name.to_string(),
                        method: None,
                        url: destination(function, None),
                    });
                }
            }
            Declaration::ClassDeclaration(class) => {
                let Some(name) = &class.id else { continue };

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
                    if has_navigation(&method.value) {
                        found.push(Target {
                            export: name.name.to_string(),
                            method: Some(key.name.to_string()),
                            url: super::classes::page_field(class, key.name.as_str())
                                .and_then(|field| destination(&method.value, Some(field))),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    found
}
