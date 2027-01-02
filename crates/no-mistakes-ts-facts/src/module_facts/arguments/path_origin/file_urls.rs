//! File URL projection and the subset whose components can prove containment.
mod directory;
use super::super::PathValueKind;
use super::{PathOrigin, Projector};
use oxc_ast::{
    ast::{Argument, CallExpression, Expression, ModuleExportName, NewExpression},
    AstKind,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ModuleFileKind {
    Native,
    Url,
}

impl<'a> Projector<'a, '_> {
    /// `new URL(relative, base)`.
    pub(super) fn url(&mut self, url: &NewExpression<'a>, depth: usize) -> PathOrigin {
        let is_url = self.node_url_constructor(&url.callee);
        let mut args = url.arguments.iter().map(Argument::as_expression);
        let (Some(Some(relative)), Some(Some(base)), true) = (args.next(), args.next(), is_url)
        else {
            return PathOrigin::unknown();
        };
        let Some(text) = self.path_text(relative, depth + 1) else {
            return PathOrigin::unknown();
        };
        let text = text.trim_matches(|character| character <= ' ');
        if text.is_empty() {
            let mut path = self.origin(base, depth + 1);
            path.mark_inexact();
            return path.with_value_kind(PathValueKind::Mutable);
        }
        let mut path = if meta_property(base, "url") {
            // URL resolution drops the module filename.
            let mut path = PathOrigin::anchored(super::PathAnchor::Module);
            if !self.module_meta_paths_stable() {
                path.mark_inexact();
            }
            path
        } else if let Some(path) = self.directory_url(base, text, depth) {
            path
        } else {
            return PathOrigin::unknown();
        };
        let suffix_start = text
            .bytes()
            .position(|byte| matches!(byte, b'?' | b'#'))
            .unwrap_or(text.len());
        let pathname = &text[..suffix_start];
        if simple_url_path(pathname) && !(pathname.is_empty() && suffix_start < text.len()) {
            let directory = pathname
                .rsplit('/')
                .next()
                .is_some_and(|part| matches!(part, "." | ".."));
            path = path.append(PathOrigin::literal(pathname));
            path.trailing_path_separator |= directory;
            path.normalized_parent_steps();
            path.url_query_or_fragment = suffix_start < text.len();
        } else if text.starts_with("./") || text.starts_with("../") {
            // The relative prefix establishes the anchor, while URL decoding can change the path.
            path.opaque_url_components = true;
            path.mark_inexact();
        } else {
            return PathOrigin::unknown();
        }
        path.with_value_kind(PathValueKind::Mutable)
    }

    fn node_url_constructor(&mut self, callee: &Expression<'a>) -> bool {
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return false;
        };
        match self.binding_symbol(id) {
            Some(symbol) => self.node_url_binding(symbol, Some("URL")),
            None => id.name == "URL" && self.global_url_stable(),
        }
    }

    fn node_url_binding(&self, symbol: oxc_semantic::SymbolId, export: Option<&str>) -> bool {
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
            return false;
        };
        if import.import_kind.is_type()
            || !matches!(
                crate::ast::js_literal(&import.source).as_ref(),
                "node:url" | "url"
            )
        {
            return false;
        }
        match (nodes.kind(declaration), export) {
            (AstKind::ImportSpecifier(binding), Some(export)) => {
                !binding.import_kind.is_type()
                    && matches!(&binding.imported, ModuleExportName::IdentifierName(name) if name.name == export)
            }
            (AstKind::ImportNamespaceSpecifier(_), None) => true,
            _ => false,
        }
    }

    pub(super) fn exact_url_conversion(
        &mut self,
        call: &CallExpression<'a>,
        name: &str,
        input: &Expression<'a>,
    ) -> bool {
        if !self.node_url_conversion(call, name) {
            return false;
        }
        match name {
            "pathToFileURL" => true,
            "fileURLToPath" => match input.get_inner_expression() {
                Expression::NewExpression(url) => self.node_url_constructor(&url.callee),
                Expression::CallExpression(call) => self.node_url_conversion(call, "pathToFileURL"),
                // The module anchor omits the filename from a bare import.meta.url.
                _ => false,
            },
            // Resolving symlinks can change the root even for a genuine Node binding.
            _ => false,
        }
    }

    pub(super) fn node_url_conversion(&self, call: &CallExpression<'a>, name: &str) -> bool {
        if !matches!(name, "pathToFileURL" | "fileURLToPath") || call.arguments.len() != 1 {
            return false;
        }
        match call.callee.get_inner_expression() {
            Expression::Identifier(id) => self
                .binding_symbol(id)
                .is_some_and(|symbol| self.node_url_binding(symbol, Some(name))),
            Expression::StaticMemberExpression(member) if member.property.name == name => {
                matches!(member.object.get_inner_expression(), Expression::Identifier(id)
                    if self.binding_symbol(id).is_some_and(|symbol| self.node_url_binding(symbol, None)))
            }
            _ => false,
        }
    }

    pub(super) fn path_input<'b>(
        &mut self,
        expr: &'b Expression<'a>,
        depth: usize,
    ) -> Option<&'b Expression<'a>> {
        if depth >= 16 {
            return None;
        }
        let inner = expr.get_inner_expression();
        if let Expression::Identifier(id) = inner {
            if let Some(init) = self.const_init(id) {
                return self.path_input(init, depth + 1);
            }
        }
        Some(inner)
    }

    pub(super) fn module_file_reference(
        &mut self,
        expression: &Expression<'a>,
        depth: usize,
    ) -> Option<ModuleFileKind> {
        match self.path_input(expression, depth) {
            None => None,
            Some(Expression::Identifier(id)) => (id.name == "__filename"
                && self.binding_symbol(id).is_none()
                && self.commonjs_paths_stable())
            .then_some(ModuleFileKind::Native),
            Some(Expression::CallExpression(call)) => (self
                .node_url_conversion(call, "fileURLToPath")
                && matches!(call.arguments.first().and_then(Argument::as_expression),
                        Some(arg) if meta_property(arg, "url"))
                && self.module_meta_paths_stable())
            .then_some(ModuleFileKind::Native),
            Some(input) if meta_property(input, "filename") && self.module_meta_paths_stable() => {
                Some(ModuleFileKind::Native)
            }
            Some(input) if meta_property(input, "url") && self.module_meta_paths_stable() => {
                Some(ModuleFileKind::Url)
            }
            _ => None,
        }
    }
}

pub(super) fn meta_property(expression: &Expression<'_>, name: &str) -> bool {
    matches!(expression.get_inner_expression(), Expression::StaticMemberExpression(member)
        if matches!(member.object, Expression::ImportMeta(_)) && member.property.name == name)
}

// Other bases and URL syntax need resolution semantics that component append lacks.
fn simple_url_path(path: &str) -> bool {
    !path.starts_with('/')
        && !path.contains("//")
        && path.split('/').all(|part| part.trim_matches(' ') == part)
        && path.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'-' | b'_' | b' ')
        })
}
