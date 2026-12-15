//! Composite path expressions: templates and path-helper calls.
use super::super::{ArgumentValue, PathValueKind};
use super::{PathAnchor, PathOrigin, Projector};
use oxc_ast::ast::*;

impl<'a> Projector<'a, '_> {
    pub(super) fn template(&mut self, template: &TemplateLiteral<'a>, depth: usize) -> PathOrigin {
        if !template.expressions.is_empty() {
            if let Some(path) = self.folded_template_path(template, depth) {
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
            path.template_suffix(template);
        }
        path.with_value_kind(PathValueKind::Scalar)
    }

    pub(super) fn call(&mut self, call: &CallExpression<'a>, depth: usize) -> PathOrigin {
        let callee = call.callee.get_inner_expression();
        if self.node_tmpdir(callee) {
            return PathOrigin::tmpdir(no_mistakes_invocation::platform::path::is_windows_host());
        }
        let (name, receiver) = match callee {
            Expression::Identifier(id) => (id.name.as_str(), None),
            Expression::StaticMemberExpression(member) => {
                let name = member.property.name.as_str();
                if name == "cwd" && self.node_process_cwd(&member.object) {
                    return PathOrigin::anchored(PathAnchor::Cwd);
                }
                (name, callee_root(&member.object))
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
        match name {
            "tmpdir" => PathOrigin::anchored(PathAnchor::SharedTemp),
            "join" | "resolve" | "normalize" => self.join_call(call, name, receiver, depth),
            "dirname" | "fileURLToPath" | "pathToFileURL" | "realpath" | "realpathSync" => {
                if name == "dirname" {
                    return self.dirname_call(call, depth);
                }
                let Some(inner) = call.arguments.first().and_then(Argument::as_expression) else {
                    return PathOrigin::unknown();
                };
                if let Some(dir) = self.module_directory(call, name, inner, depth + 1) {
                    return dir;
                }
                let mut origin = self.origin(inner, depth + 1);
                let kind = if name == "pathToFileURL"
                    || (matches!(name, "realpath" | "realpathSync") && call.arguments.len() != 1)
                {
                    PathValueKind::Mutable
                } else {
                    PathValueKind::Scalar
                };
                let depth = origin.module_url_dirname_depth.take();
                let module_url_directory = name == "fileURLToPath" && depth.is_some_and(|d| d > 0);
                if self.exact_url_conversion(call, name, inner, module_url_directory) {
                    if let Some(depth) = depth.filter(|_| module_url_directory) {
                        origin.apply_module_url_dirname_steps(depth);
                    }
                    origin.resolve_relative_base();
                } else {
                    origin.mark_inexact();
                }
                origin.with_value_kind(kind)
            }
            _ => self
                .getter_origin(call, depth)
                .or_else(|| self.imported_getter(call))
                .unwrap_or_else(PathOrigin::unknown),
        }
    }

    pub(in super::super) fn path_text(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> Option<String> {
        if depth >= 16 {
            return None;
        }
        match expression.get_inner_expression() {
            Expression::TemplateLiteral(template) => self.template_text(template, depth, false),
            Expression::Identifier(id) => self
                .const_init(id)
                .and_then(|init| self.path_text(init, depth + 1)),
            _ => match self.value(expression, depth) {
                ArgumentValue::Scalar(serde_json::Value::String(path)) => Some(path),
                _ => None,
            },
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
    let mut path = PathOrigin::anchored(PathAnchor::Temp).with_value_kind(kind);
    path.temp_sites.push(call.span.start);
    path
}

pub(super) use temp_directory as disposable_origin;
