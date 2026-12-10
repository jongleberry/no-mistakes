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
        let exact = matches!(base.get_inner_expression(), Expression::StaticMemberExpression(member)
            if matches!(member.object, Expression::ImportMeta(_)) && member.property.name == "url")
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
        let Some(symbol) = self.binding_symbol(id) else {
            return id.name == "URL";
        };
        let nodes = self.semantic.nodes();
        let declaration = self.semantic.scoping().symbol_declaration(symbol);
        matches!(nodes.kind(declaration), AstKind::ImportSpecifier(binding)
            if !binding.import_kind.is_type()
            && matches!(&binding.imported, ModuleExportName::IdentifierName(name) if name.name == "URL"))
            && matches!(nodes.parent_kind(declaration), AstKind::ImportDeclaration(import)
                if !import.import_kind.is_type()
                && matches!(crate::ast::js_literal(&import.source).as_ref(), "node:url" | "url"))
    }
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
