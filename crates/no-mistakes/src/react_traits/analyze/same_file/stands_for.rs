//! The component that a declaration without elements of its own renders:
//! `const Body = Loader`, `memo(Loader)`, `lazy(() => import("./Loader"))`.

use super::SameFile;
use crate::codebase::ts_source::facts::react_analysis::component::RenderedChild;
use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind, Statement};
use oxc_span::Span;

impl SameFile<'_> {
    /// The child of the declaration at `span`, and the name it was written with.
    pub(crate) fn stands_for(&self, span: Span) -> Option<(String, RenderedChild)> {
        self.target(self.initializers.get(&span).copied()?)
    }

    fn target(&self, expression: &Expression<'_>) -> Option<(String, RenderedChild)> {
        let expression = expression.get_inner_expression();
        let Expression::CallExpression(call) = expression else {
            return self.reference(expression);
        };
        let first = call.arguments.first()?.as_expression()?;
        match callee_name(call)? {
            "memo" | "forwardRef" => self.target(first),
            "lazy" | "dynamic" => {
                let (specifier, name) = loaded(first)?;
                let child = RenderedChild {
                    name,
                    specifier: Some(specifier),
                };
                Some((String::new(), child))
            }
            _ => None,
        }
    }

    /// `Loader` or `ui.Loader`, written as a value.
    pub(super) fn reference(&self, expression: &Expression<'_>) -> Option<(String, RenderedChild)> {
        let (root, member) = match expression {
            Expression::Identifier(id) => (id.name.as_str(), None),
            Expression::StaticMemberExpression(member) => match &member.object {
                Expression::Identifier(id) => {
                    (id.name.as_str(), Some(member.property.name.as_str()))
                }
                _ => return None,
            },
            _ => return None,
        };
        let child = self.resolve(root, member)?;
        Some((root.to_string(), child))
    }
}

/// `memo` for `memo(…)` and `React.memo(…)`.
fn callee_name<'a>(call: &'a CallExpression<'_>) -> Option<&'a str> {
    match &call.callee {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) => match &member.object {
            Expression::Identifier(object) if object.name == "React" => {
                Some(member.property.name.as_str())
            }
            _ => None,
        },
        _ => None,
    }
}

/// The specifier and export that a loader for `lazy` or `dynamic` gives.
pub(crate) fn loaded(loader: &Expression<'_>) -> Option<(String, String)> {
    loaded_result(returned(loader)?)
}

pub(crate) fn loaded_result(body: &Expression<'_>) -> Option<(String, String)> {
    if let Some(specifier) = imported(body) {
        return Some((specifier, "default".to_string()));
    }
    // `import("./x").then((x) => x.Name)`, or `=> ({ default: x.Name })`.
    let Expression::CallExpression(then) = body else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &then.callee else {
        return None;
    };
    if member.property.name != "then" {
        return None;
    }
    let specifier = imported(&member.object)?;
    let callback = then
        .arguments
        .first()?
        .as_expression()?
        .get_inner_expression();
    let params = match callback {
        Expression::ArrowFunctionExpression(arrow) => &arrow.params,
        Expression::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    let parameter = params.items.first()?.pattern.get_binding_identifier()?;
    let picked = returned(callback)?;
    let picked = match picked {
        Expression::ObjectExpression(object) => match object.properties.as_slice() {
            [ObjectPropertyKind::ObjectProperty(property)]
                if property
                    .key
                    .static_name()
                    .is_some_and(|key| key == "default") =>
            {
                property.value.get_inner_expression()
            }
            _ => return None,
        },
        other => other,
    };
    let Expression::StaticMemberExpression(picked) = picked else {
        return None;
    };
    // A selector returning another object does not select this module's export.
    let Expression::Identifier(receiver) = picked.object.get_inner_expression() else {
        return None;
    };
    (receiver.name == parameter.name).then(|| (specifier, picked.property.name.to_string()))
}

pub(crate) fn imported(expression: &Expression<'_>) -> Option<String> {
    let Expression::ImportExpression(import) = expression.get_inner_expression() else {
        return None;
    };
    no_mistakes_ts_facts::extract::static_import_specifier(&import.source)
}

/// What a function with one result returns.
pub(crate) fn returned<'a, 'b>(function: &'b Expression<'a>) -> Option<&'b Expression<'a>> {
    let body = match function.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => {
            if let Some(expression) = arrow.get_expression() {
                return Some(expression.get_inner_expression());
            }
            arrow.get_function_body()?
        }
        Expression::FunctionExpression(function) => function.body.as_ref()?,
        _ => return None,
    };
    match body.statements.as_slice() {
        [Statement::ReturnStatement(statement)] => {
            Some(statement.argument.as_ref()?.get_inner_expression())
        }
        _ => None,
    }
}
