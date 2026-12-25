//! Property reads, including the scalar shape of an imported constant object.

use super::super::super::Expr;
use super::super::ops::member;
use super::super::val::{Path, Val};
use super::super::Machine;

impl Machine<'_> {
    pub(in crate::embedded::helpers::program::exec) fn eval_member(
        &mut self,
        object: &Expr,
        property: &str,
        path: Path,
    ) -> Option<Vec<(Path, Val)>> {
        let imported_name = match object {
            Expr::Ident(name) => Some(name),
            _ => None,
        };
        let mut out = Vec::new();
        for (path, value) in self.eval(object, path)? {
            let mut value = member(&value, property)?;
            let scalar = matches!(value, Val::Free)
                && imported_name
                    .is_some_and(|name| self.callees.scalar_member_constant(name, property));
            if scalar {
                value = Val::Unknown;
            }
            self.may_read(&value, &path)?;
            out.push((path, value));
        }
        Some(out)
    }
}
