use super::{ast::CallExpression, unwrap_ts_wrappers, ScopeVisitor};
use crate::embedded::helpers::SiteArg;
use crate::embedded::walk::const_literals::Holder;
use oxc_ast::ast::Expression;

impl ScopeVisitor<'_> {
    /// Keep only the fragment holder. Other literal domains and aliases still
    /// see the ordinary escape. A single bare argument leaves no intervening
    /// argument evaluation that could change the saved object.
    pub(super) fn projected_holder(
        &self,
        call: &CallExpression<'_>,
    ) -> Option<(usize, String, Holder)> {
        let [arg] = call.arguments.as_slice() else {
            return None;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(arg.as_expression()?) else {
            return None;
        };
        let name = id.name.as_str();
        let value = self.literal_objects.holder(&self.scopes, name)??;
        // Keep earlier imported calls in the chain so settlement must prove
        // every reader before exposing the original fields.
        // A conditional can select the whole options object. Keep its arms
        // together so a later reader cannot combine fields from different arms.
        let readable = match &value {
            SiteArg::Object(_) | SiteArg::AfterRead(_) => true,
            SiteArg::Choice(arms) => arms.iter().all(|arm| matches!(arm, SiteArg::Object(_))),
            _ => false,
        };
        if !readable {
            return None;
        }
        let scope = self
            .scopes
            .iter()
            .rposition(|frame| frame.contains_key(name))?;
        let result = match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member)
                if member.property.name == "log"
                    && matches!(&member.object, Expression::Identifier(obj) if obj.name == "console")
                    && self.binding("console").is_none()
                    && !self.functions.is_tag_shadowed("console")
                    && !self.imported_names.contains("console") =>
            {
                value
            }
            Expression::Identifier(helper) if !self.shadowed_locally(helper.name.as_str()) => {
                let callee = helper.name.as_str();
                if self.functions.projects_sql_fields(callee) {
                    value
                } else if self.imported_names.contains(callee) {
                    SiteArg::AfterRead((callee.to_owned(), value).into())
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        Some((scope, name.to_owned(), Holder::Arg(result)))
    }
}
