//! Path arguments for imported calls and the exact import.meta glob API.
use super::super::{ArgumentValue, ArgumentValues};
use super::composite::callee_root;
use super::glob_evidence::{apply_glob_cwd, CwdError};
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
        provenance: &mut super::super::PathProvenance,
    ) -> Option<PathOrigin> {
        let meta_glob = is_import_meta_glob(&call.callee);
        if !meta_glob && !self.imported_callee(&call.callee, imported, 0) {
            return None;
        }
        if meta_glob {
            return Some(vite_glob_path(self.argument_origin(call, 0)?, arguments));
        }
        if let Some(Expression::ArrayExpression(array)) = self
            .argument_expression(call, 0)
            .map(Expression::get_inner_expression)
        {
            if array.elements.is_empty() || array.elements.len() > 16 {
                return Some(PathOrigin::unknown());
            }
            let callback = provenance.second_arg_callbacks.contains(&call.span.start);
            let cwd = if callback {
                Ok(None)
            } else {
                self.glob_cwd(call, true)
            };
            let elements = array
                .elements
                .iter()
                .map(|element| {
                    self.project_glob_array_element(element.as_expression(), cwd.clone())
                })
                .collect();
            let mut projected = PathOrigin::alternatives(elements);
            if callback {
                // Only the resolved Node callback overload can omit options.
                provenance
                    .callback_arrays
                    .insert(call.span.start, projected.clone());
                projected.mark_inexact();
            }
            return Some(projected);
        }
        let origin = self.argument_origin(call, 0)?;
        if origin.anchor != PathAnchor::Relative {
            return Some(origin);
        }
        Some(apply_glob_cwd(origin, self.glob_cwd(call, false)))
    }

    fn glob_cwd(
        &mut self,
        call: &CallExpression<'a>,
        array: bool,
    ) -> Result<Option<PathOrigin>, CwdError> {
        // `glob(pattern, { cwd })` resolves the pattern against `cwd`; options this
        // pass cannot read leave a relative pattern with an unknown base.
        let options = match self.expanded_argument(call, 1) {
            Some(Some(options)) => options,
            Some(None) => return Ok(None),
            None => return Err(CwdError::Inexact),
        };
        if matches!(options.get_inner_expression(), Expression::Identifier(id)
            if id.name == "undefined" && self.binding_symbol(id).is_none())
        {
            return Ok(None);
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
            return Err(CwdError::Inexact);
        }
        let (mut paths, unknown) = self.project_object(options, 0, |origin, value| (origin, value));
        match paths.remove("cwd") {
            Some((ref cwd, value)) if array && !self.array_cwd(value, cwd) => {
                Err(CwdError::Unknown)
            }
            Some((mut cwd, _)) => {
                cwd.clear_glob_syntax();
                Ok(Some(cwd))
            }
            None if unknown => Err(CwdError::Unknown),
            None => Ok(None),
        }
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
