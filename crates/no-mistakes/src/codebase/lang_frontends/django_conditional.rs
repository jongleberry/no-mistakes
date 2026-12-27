use super::{name, Expr, Reader, Stmt};
use ruff_python_ast::visitor::{walk_expr, Visitor};

/// Nested assignments may only run for some settings. Record the source
/// location without treating any branch as unconditional.
pub(super) fn check(stmt: &Stmt, reader: &mut Reader<'_>) {
    struct Nested<'a, 'b>(&'a mut Reader<'b>);
    impl<'ast> Visitor<'ast> for Nested<'_, '_> {
        fn visit_expr(&mut self, expr: &'ast Expr) {
            if let Expr::Name(id) = expr {
                if id.id.as_str() == "urlpatterns" || self.0.lists.contains_key(id.id.as_str()) {
                    self.0
                        .conditional
                        .push((self.0.line(expr), "Unresolved Django URL pattern".into()));
                    return;
                }
            }
            if let Expr::Call(call) = expr {
                if let Expr::Attribute(method) = call.func.as_ref() {
                    if method.attr.as_str() == "register"
                        && name(&method.value).is_some_and(|key| self.0.routers.contains_key(key))
                    {
                        self.0
                            .conditional
                            .push((self.0.line(expr), "Unresolved Django URL pattern".into()));
                        return;
                    }
                }
            }
            walk_expr(self, expr);
        }
    }
    Nested(reader).visit_stmt(stmt);
}
