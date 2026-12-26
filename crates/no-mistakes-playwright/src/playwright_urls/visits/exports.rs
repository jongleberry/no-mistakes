use super::{awaited, Target};
use oxc_ast::ast::{Argument, BindingPattern, Expression, Function, Statement};
use oxc_semantic::Semantic;

/// Retain the function only until the shared semantic pass populates its
/// references. The linked facts own just the names and destinations.
enum Source<'a> {
    Function(&'a Function<'a>, usize),
    Factory(&'a Expression<'a>),
}

pub struct Candidate<'a> {
    pub local: &'a str,
    export: String,
    method: Option<String>,
    source: Source<'a>,
    field: Option<&'a str>,
}

impl Candidate<'_> {
    pub fn resolve(self, semantic: &Semantic<'_>) -> Option<Target> {
        let mut urls = Vec::new();
        let uncertain = match self.source {
            Source::Function(function, count) => {
                if self.method.is_none() || self.field.is_some() {
                    collect(function, self.field, semantic, &mut urls);
                }
                urls.len() != count
            }
            Source::Factory(callee) => {
                if !candidates::factory_navigates(callee, semantic) {
                    return None;
                }
                // A goto in the factory need not run when its result is called.
                true
            }
        };
        Some(Target {
            export: self.export,
            method: self.method,
            uncertain,
            urls,
        })
    }
}

fn collect(
    function: &Function<'_>,
    field: Option<&str>,
    semantic: &Semantic<'_>,
    urls: &mut Vec<String>,
) {
    if function.generator || function.params.rest.is_some() {
        return;
    }
    let Some(body) = &function.body else { return };
    for statement in &body.statements {
        if let Some((url, stable)) = literal(statement, function, field, semantic) {
            urls.push(url);
            if !stable {
                break;
            }
            continue;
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
                    _ => match awaited(statement) {
                        Some(call) => call,
                        None => break,
                    },
                };
                if !simple_call(call, function, field, semantic) {
                    break;
                }
            }
            _ => break,
        }
    }
}

// A call on this could swap out the page before the visit. Only cross
// simple logging or page calls whose arguments cannot write the receiver.
fn simple_call(
    call: &oxc_ast::ast::CallExpression<'_>,
    function: &Function<'_>,
    field: Option<&str>,
    semantic: &Semantic<'_>,
) -> bool {
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return false;
    };
    let Expression::Identifier(owner) = &member.object else {
        return false;
    };
    let page = field.is_none()
        && matches!(
            member.property.name.as_str(),
            "waitForLoadState" | "waitForURL" | "waitForTimeout"
        )
        && matches!(function.params.items.first().map(|p| &p.pattern),
            Some(BindingPattern::BindingIdentifier(id)) if id.name == owner.name);
    let logging = matches!(
        member.property.name.as_str(),
        "log" | "info" | "debug" | "warn" | "error"
    ) && owner.name == "console"
        && owner
            .reference_id
            .get()
            .is_some_and(|r| semantic.scoping().get_reference(r).symbol_id().is_none());
    (logging || page)
        && call
            .arguments
            .iter()
            .all(|arg| arg.as_expression().is_some_and(Expression::is_literal))
}

fn literal(
    statement: &Statement<'_>,
    function: &Function<'_>,
    field: Option<&str>,
    semantic: &Semantic<'_>,
) -> Option<(String, bool)> {
    let call = awaited(statement)?;
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    if member.optional || member.property.name != "goto" {
        return None;
    }
    match (&member.object, field) {
        (Expression::Identifier(_), None) => {
            let BindingPattern::BindingIdentifier(page) = &function.params.items.first()?.pattern
            else {
                return None;
            };
            let id = page.symbol_id.get()?;
            if !semantic.scoping().symbol_redeclarations(id).is_empty()
                || super::symbol(semantic, &member.object) != Some(id)
            {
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
    // The receiver is evaluated before options. An effectful option can
    // change it for the next statement, even when this URL is literal.
    let stable = call.arguments.iter().skip(1).all(|arg| match arg {
        Argument::ObjectExpression(options) => options.properties.iter().all(|property| {
            matches!(property, oxc_ast::ast::ObjectPropertyKind::ObjectProperty(p)
                if !p.key.is_computed() && p.value.is_literal())
        }),
        _ => false,
    });
    Some((crate::ast::js_literal(url).into_owned(), stable))
}

mod candidates;
pub use candidates::targets;
