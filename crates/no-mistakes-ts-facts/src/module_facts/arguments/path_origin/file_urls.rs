//! File URL projection and the subset whose components can prove containment.
use super::super::{ArgumentValue, PathValueKind};
use super::{PathOrigin, Projector};
use oxc_ast::{ast::*, AstKind};

impl<'a> Projector<'a, '_> {
    /// `new URL(relative, base)`.
    pub(super) fn url(&mut self, url: &NewExpression<'a>, depth: usize) -> PathOrigin {
        let is_url = self.node_url_constructor(&url.callee);
        let mut args = url.arguments.iter().map(Argument::as_expression);
        let (Some(Some(relative)), Some(Some(base)), true) = (args.next(), args.next(), is_url)
        else {
            return PathOrigin::unknown();
        };
        let exact = meta_property(base, "url")
            && matches!(self.value(relative, depth + 1),
                ArgumentValue::Scalar(serde_json::Value::String(path)) if simple_url_path(&path));
        let mut path = self
            .origin(base, depth + 1)
            .append(self.origin(relative, depth + 1));
        if !exact {
            path.mark_inexact();
        }
        path.with_value_kind(PathValueKind::Mutable)
    }

    fn node_url_constructor(&self, callee: &Expression<'a>) -> bool {
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return false;
        };
        self.binding_symbol(id).map_or(id.name == "URL", |symbol| {
            self.node_url_import(symbol, "URL")
        })
    }

    fn node_url_import(&self, symbol: oxc_semantic::SymbolId, export: &str) -> bool {
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        matches!(nodes.kind(declaration), AstKind::ImportSpecifier(binding)
            if !binding.import_kind.is_type()
            && matches!(&binding.imported, ModuleExportName::IdentifierName(name) if name.name == export))
            && matches!(nodes.parent_kind(declaration), AstKind::ImportDeclaration(import)
                if !import.import_kind.is_type()
                && matches!(crate::ast::js_literal(&import.source).as_ref(), "node:url" | "url"))
    }

    pub(super) fn exact_url_conversion(
        &self,
        call: &CallExpression<'a>,
        name: &str,
        input: &Expression<'a>,
    ) -> bool {
        if !self.named_url_conversion(call, name) {
            return false;
        }
        match name {
            "pathToFileURL" => true,
            "fileURLToPath" => match input.get_inner_expression() {
                Expression::NewExpression(url) => self.node_url_constructor(&url.callee),
                Expression::CallExpression(call) => {
                    self.named_url_conversion(call, "pathToFileURL")
                }
                other => meta_property(other, "url"),
            },
            // Resolving symlinks can change the root even for a genuine Node binding.
            _ => false,
        }
    }

    fn named_url_conversion(&self, call: &CallExpression<'a>, name: &str) -> bool {
        matches!(name, "pathToFileURL" | "fileURLToPath")
            && call.arguments.len() == 1
            && matches!(call.callee.get_inner_expression(), Expression::Identifier(id)
                if self.binding_symbol(id).is_some_and(|symbol| self.node_url_import(symbol, name)))
    }

    pub(super) fn module_file_reference(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> bool {
        if depth >= 16 {
            return false;
        }
        match expression.get_inner_expression() {
            Expression::Identifier(id) => {
                (id.name == "__filename"
                    && self.binding_symbol(id).is_none()
                    && self.commonjs_paths_stable())
                    || self
                        .const_init(id)
                        .is_some_and(|init| self.module_file_reference(init, depth + 1))
            }
            Expression::CallExpression(call) => {
                let [arg] = call.arguments.as_slice() else {
                    return false;
                };
                self.named_url_conversion(call, "fileURLToPath")
                    && arg
                        .as_expression()
                        .is_some_and(|arg| meta_property(arg, "url"))
                    && self.module_meta_paths_stable()
            }
            other => meta_property(other, "filename") && self.module_meta_paths_stable(),
        }
    }
}

fn meta_property(expression: &Expression<'_>, name: &str) -> bool {
    matches!(expression.get_inner_expression(), Expression::StaticMemberExpression(member)
        if matches!(member.object, Expression::ImportMeta(_)) && member.property.name == name)
}

// Other bases and URL syntax need resolution semantics that component append lacks.
fn simple_url_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains("//")
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'-' | b'_'))
}
