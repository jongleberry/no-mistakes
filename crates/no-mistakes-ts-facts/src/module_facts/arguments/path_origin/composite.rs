//! Composite path expressions: templates, `new URL`, and path-helper calls.
use super::super::{ArgumentValue, PathValueKind};
use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::ast::*;

impl<'a> Projector<'a, '_> {
    pub(super) fn template(&mut self, template: &TemplateLiteral<'a>, depth: usize) -> PathOrigin {
        if !template.expressions.is_empty() {
            if let Some(path) = self.static_template_path(template, depth) {
                return path;
            }
        }
        let mut acc: Option<PathOrigin> = None;
        for (index, quasi) in template.quasis.iter().enumerate() {
            let text = crate::ast::template_quasi_text(quasi);
            let pieces = (!text.is_empty())
                .then(|| PathOrigin::literal(&text))
                .into_iter();
            let expression = template
                .expressions
                .get(index)
                .map(|e| self.origin(e, depth + 1));
            for piece in pieces.chain(expression) {
                acc = Some(match acc.take() {
                    None => piece,
                    Some(prefix) => prefix.append(piece),
                });
            }
        }
        let mut path = acc.unwrap_or_else(|| PathOrigin::literal(""));
        if !template.expressions.is_empty() {
            path.mark_inexact();
        }
        path.with_value_kind(PathValueKind::Scalar)
    }

    fn static_template_path(
        &mut self,
        template: &TemplateLiteral<'a>,
        depth: usize,
    ) -> Option<PathOrigin> {
        let mut combined = String::new();
        for (index, quasi) in template.quasis.iter().enumerate() {
            quasi.value.cooked?;
            combined.push_str(&crate::ast::template_quasi_text(quasi));
            if let Some(expression) = template.expressions.get(index) {
                let ArgumentValue::Scalar(serde_json::Value::String(value)) =
                    self.value(expression, depth + 1)
                else {
                    return None;
                };
                combined.push_str(&value);
            }
            if combined.len() > 4096 {
                return None;
            }
        }
        Some(PathOrigin::literal(&combined))
    }

    /// `new URL(relative, base)`.
    pub(super) fn url(&mut self, url: &NewExpression<'a>, depth: usize) -> PathOrigin {
        let is_url = matches!(&url.callee, Expression::Identifier(id) if id.name == "URL");
        let mut args = url.arguments.iter().filter_map(Argument::as_expression);
        let (Some(relative), Some(base), true) = (args.next(), args.next(), is_url) else {
            return PathOrigin::unknown();
        };
        let relative = self.origin(relative, depth + 1);
        self.origin(base, depth + 1)
            .append(relative)
            .with_value_kind(PathValueKind::Mutable)
    }

    pub(super) fn call(&mut self, call: &CallExpression<'a>, depth: usize) -> PathOrigin {
        let callee = call.callee.get_inner_expression();
        if self.node_tmpdir(callee) {
            return PathOrigin::tmpdir(no_mistakes_invocation::platform::path::is_windows_host());
        }
        let (name, receiver) = match callee {
            Expression::Identifier(id) => (id.name.as_str(), None),
            Expression::StaticMemberExpression(member) => {
                (member.property.name.as_str(), callee_root(&member.object))
            }
            _ => return PathOrigin::unknown(),
        };
        if let Some(result) = self.temp_factory_result(callee) {
            return match result {
                super::temp_factories::TempReturn::Directory => temp_directory(call),
                super::temp_factories::TempReturn::Promise
                | super::temp_factories::TempReturn::Callback => PathOrigin::unknown(),
            };
        }
        let mut args = call.arguments.iter().map(Argument::as_expression);
        match name {
            "tmpdir" => PathOrigin::anchored(PathAnchor::SharedTemp),
            "cwd" if receiver == Some("process") => PathOrigin::anchored(PathAnchor::Cwd),
            "join" | "resolve" | "normalize" => {
                let native = self.node_path_helper(callee, name);
                if !native && receiver.is_some_and(|r| !matches!(r, "path" | "posix" | "win32")) {
                    return PathOrigin::unknown();
                }
                let mut acc: Option<PathOrigin> = None;
                for arg in args {
                    let part = arg.map_or_else(PathOrigin::unknown, |e| self.origin(e, depth + 1));
                    acc = Some(acc.take().map_or(part.clone(), |prefix| {
                        if name == "resolve" {
                            prefix.resolve_append(part)
                        } else {
                            prefix.append(part)
                        }
                    }));
                }
                let mut path = acc.unwrap_or_else(PathOrigin::unknown);
                if !native {
                    path.mark_inexact();
                }
                path.with_value_kind(PathValueKind::Scalar)
            }
            "dirname" | "fileURLToPath" | "pathToFileURL" | "realpath" | "realpathSync" => {
                let Some(Some(inner)) = args.next() else {
                    return PathOrigin::unknown();
                };
                let origin = self.origin(inner, depth + 1);
                let kind = if name == "pathToFileURL"
                    || (matches!(name, "realpath" | "realpathSync") && call.arguments.len() != 1)
                {
                    PathValueKind::Mutable
                } else {
                    PathValueKind::Scalar
                };
                if name == "dirname" {
                    origin
                        .parent(
                            matches!(callee, Expression::Identifier(_))
                                && self.node_path_helper(callee, name),
                        )
                        .with_value_kind(kind)
                } else {
                    origin.with_value_kind(kind)
                }
            }
            _ => self
                .getter_origin(call, depth)
                .or_else(|| self.imported_getter(call))
                .unwrap_or_else(PathOrigin::unknown),
        }
    }
}

pub(in super::super) fn imported_locals(
    facts: &super::super::super::TypeScriptModuleFacts,
) -> crate::fx::FxHashSet<&str> {
    let mut locals: crate::fx::FxHashSet<&str> = facts
        .imports
        .iter()
        .filter(|import| !import.type_only)
        .flat_map(|import| import.bindings.iter())
        .filter(|binding| !binding.type_only)
        .map(|binding| binding.local.as_str())
        .collect();
    locals.extend(
        facts
            .require_bindings
            .iter()
            .map(|binding| binding.local.as_str()),
    );
    locals
}

/// Leftmost identifier of a static member chain.
pub(in super::super) fn callee_root<'a>(expression: &'a Expression<'_>) -> Option<&'a str> {
    match expression.get_inner_expression() {
        Expression::Identifier(id) => Some(id.name.as_str()),
        Expression::StaticMemberExpression(member) => callee_root(&member.object),
        _ => None,
    }
}

pub(super) fn temp_directory(call: &CallExpression<'_>) -> PathOrigin {
    let kind = if call.arguments.len() == 1 {
        PathValueKind::Scalar
    } else {
        PathValueKind::Mutable
    };
    PathOrigin::anchored(PathAnchor::Temp).with_value_kind(kind)
}

pub(super) fn disposable_origin(call: &CallExpression<'_>) -> PathOrigin {
    temp_directory(call)
}
