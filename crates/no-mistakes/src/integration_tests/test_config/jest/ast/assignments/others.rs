use super::{is_config, line_number, option_key, setup, unwrap_ts_wrappers, Unread, Visit};
use crate::integration_tests::types::VitestSetupDependency;
use oxc_ast::ast::{AssignmentExpression, CallExpression, Expression};
use oxc_ast_visit::walk;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct Others<'n> {
    pub(super) names: &'n BTreeSet<String>,
    pub(super) source: &'n str,
    pub(super) path: &'n Path,
    pub(super) applied: BTreeSet<u32>,
    pub(super) found: Vec<Unread>,
    pub(super) changed: Option<(u32, Vec<VitestSetupDependency>)>,
}

impl<'a> Visit<'a> for Others<'_> {
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let Some(member) = assignment.left.as_member_expression() {
            let name = member.static_property_name();
            if self.changed.is_none()
                && name.is_some_and(|name| name == "projects" || name == "roots")
                && is_config(member.object(), self.names)
            {
                let line = line_number(self.source, assignment.span.start) as u32;
                let setups = setup::unread(None, self.source, &assignment.right, self.path, line);
                self.changed = Some((line, setups));
            }
            let key = option_key(member)
                .filter(|key| *key != "moduleNameMapper" || is_config(member.object(), self.names));
            let computed =
                member.static_property_name().is_none() && is_config(member.object(), self.names);
            if (key.is_some() || computed) && !self.applied.contains(&assignment.span.start) {
                let line = line_number(self.source, assignment.span.start) as u32;
                self.found.push(Unread {
                    key,
                    path: self.path.to_path_buf(),
                    line,
                    setups: setup::unread(key, self.source, &assignment.right, self.path, line),
                });
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.changed.is_none() && !self.applied.contains(&call.span.start) {
            if let Expression::StaticMemberExpression(callee) = unwrap_ts_wrappers(&call.callee) {
                let target = call
                    .arguments
                    .first()
                    .and_then(|first| first.as_expression());
                if callee.object.is_specific_id("Object")
                    && callee.property.name == "assign"
                    && target.is_some_and(|target| is_config(target, self.names))
                {
                    let line = line_number(self.source, call.span.start) as u32;
                    let setups = setup::unread(None, self.source, &call.callee, self.path, line);
                    self.changed = Some((line, setups));
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
