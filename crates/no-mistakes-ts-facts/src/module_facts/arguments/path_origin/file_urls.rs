//! File URL projection and the subset whose components can prove containment.
use super::super::{ArgumentValue, PathValueKind};
use super::{PathOrigin, Projector};
use oxc_ast::ast::*;

impl<'a> Projector<'a, '_> {
    /// `new URL(relative, base)`.
    pub(super) fn url(&mut self, url: &NewExpression<'a>, depth: usize) -> PathOrigin {
        let is_url = matches!(url.callee.get_inner_expression(),
            Expression::Identifier(id) if id.name == "URL" && self.binding_symbol(id).is_none());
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
}

// Other bases and URL syntax need resolution semantics that component append lacks.
fn simple_url_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && path
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'-' | b'_'))
}
