//! Path arguments for imported calls and the exact import.meta glob API.
use super::super::{ArgumentValue, ArgumentValues};
use super::composite::callee_root;
use super::{PathAnchor, PathOrigin, Projector};
use crate::fx::FxHashSet;
use oxc_ast::ast::*;

impl<'a> Projector<'a, '_> {
    fn imported_callee(
        &mut self,
        callee: &Expression<'a>,
        imported: &FxHashSet<&str>,
        depth: usize,
    ) -> bool {
        if depth >= 16 || !self.take() {
            return false;
        }
        let Some(root) = callee_root(callee) else {
            return false;
        };
        if imported.contains(root) {
            return true;
        }
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return false;
        };
        self.const_init(id)
            .is_some_and(|init| self.imported_callee(init, imported, depth + 1))
    }

    pub(in super::super) fn call_path(
        &mut self,
        call: &CallExpression<'a>,
        imported: &FxHashSet<&str>,
        arguments: &ArgumentValues,
    ) -> Option<PathOrigin> {
        let meta_glob = is_import_meta_glob(&call.callee);
        if !meta_glob && !self.imported_callee(&call.callee, imported, 0) {
            return None;
        }
        let mut origin = self.argument_origin(call, 0)?;
        if meta_glob {
            return Some(vite_glob_path(origin, arguments));
        }
        // `glob(pattern, { cwd })` resolves the pattern against `cwd`; options this
        // pass cannot read leave a relative pattern with an unknown base.
        if origin.anchor != PathAnchor::Relative {
            return Some(origin);
        }
        let options = match self.expanded_argument(call, 1) {
            Some(Some(options)) => options,
            Some(None) => return Some(origin),
            None => {
                origin.mark_inexact();
                return Some(origin);
            }
        };
        if matches!(options.get_inner_expression(), Expression::Identifier(id)
            if id.name == "undefined" && self.binding_symbol(id).is_none())
        {
            return Some(origin);
        }
        let kind = match options.get_inner_expression() {
            Expression::Identifier(id) => self
                .const_init(id)
                .map(Expression::get_inner_expression)
                .unwrap_or(options.get_inner_expression()),
            other => other,
        };
        if !matches!(
            kind,
            Expression::ObjectExpression(_) | Expression::Identifier(_)
        ) {
            origin.mark_inexact();
            return Some(origin);
        }
        let (mut paths, unknown) = self.object_shape(options, 0);
        Some(match paths.remove("cwd") {
            Some(mut cwd) => {
                cwd.clear_glob_syntax();
                cwd.append(origin)
            }
            None if unknown => PathOrigin::unknown(),
            None => origin,
        })
    }
}

fn vite_glob_path(mut pattern: PathOrigin, arguments: &ArgumentValues) -> PathOrigin {
    if arguments.spread_from.is_some_and(|index| index <= 1) {
        return PathOrigin::unknown();
    }
    let Some(ArgumentValue::Scalar(serde_json::Value::String(text))) = arguments.values.first()
    else {
        pattern.mark_inexact();
        return pattern;
    };
    let mut directory = PathOrigin::anchored(PathAnchor::Module);
    if text.starts_with("**") {
        directory.mark_inexact();
        return directory;
    }
    if text.starts_with('/') {
        // The Vite project root may differ from the analysis root.
        pattern.mark_inexact();
        return pattern;
    }
    // Bare aliases resolve through Vite's project configuration.
    if !text.starts_with("./") && !text.starts_with("../") {
        return PathOrigin::unknown();
    }
    let options = match arguments.values.get(1) {
        None => return directory.append(pattern),
        Some(ArgumentValue::Object(options)) => options,
        _ => return PathOrigin::unknown(),
    };
    let base = match options.get("base") {
        None => directory,
        Some(ArgumentValue::Scalar(serde_json::Value::String(base)))
            if vite_relative_base(base) =>
        {
            directory.append(PathOrigin::literal(base))
        }
        _ => return PathOrigin::unknown(),
    };
    let mut base = base;
    base.clear_glob_syntax();
    base.normalized_parent_steps();
    base.append(pattern)
}

fn vite_relative_base(base: &str) -> bool {
    (matches!(base, "." | "..") || base.starts_with("./") || base.starts_with("../"))
        && !base.contains(['*', '?', ':'])
        && base
            .split('/')
            .all(|part| part == ".." || PathOrigin::is_simple_glob(part))
}

fn is_import_meta_glob(expression: &Expression<'_>) -> bool {
    match expression.get_inner_expression() {
        Expression::StaticMemberExpression(member) => {
            matches!(
                member.object.get_inner_expression(),
                Expression::ImportMeta(_)
            ) && matches!(member.property.name.as_str(), "glob" | "globEager")
        }
        Expression::ComputedMemberExpression(member) => {
            matches!(
                member.object.get_inner_expression(),
                Expression::ImportMeta(_)
            ) && matches!(member.expression.get_inner_expression(),
                    Expression::StringLiteral(name) if matches!(name.value.as_str(), Some("glob" | "globEager")))
        }
        _ => false,
    }
}
