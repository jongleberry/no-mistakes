use super::{Framework, ServerRouteVisitor};
use crate::server_routes_extract::model::PluginMount;
use crate::text::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl ServerRouteVisitor<'_> {
    // Only a direct pass of the receiver preserves the caller's mount.
    pub(super) fn direct_helper(&mut self, call: &CallExpression<'_>) {
        let (Expression::Identifier(helper), Some(Argument::Identifier(arg))) =
            (&call.callee, call.arguments.first())
        else {
            return;
        };
        if !self
            .facts
            .plugin_functions
            .contains_key(helper.name.as_str())
        {
            return;
        }
        let parent = self.const_strings.receiver(arg.name.as_str()).to_owned();
        let bound = self
            .facts
            .bindings
            .get(&parent)
            .is_some_and(|b| b.framework == Framework::Fastify);
        if !bound && !self.const_strings.is_receiver(&parent) {
            return;
        }
        self.facts.plugin_mounts.push(PluginMount {
            bound,
            imported: helper.name.to_string(),
            wrapper: None,
            wrapper_key: String::new(),
            loader: self.loader(call, &parent),
            source: String::new(),
            parent,
            prefix: Some(String::new()),
            outer: Some(String::new()),
            line: line_number(self.source, call.span.start),
        });
    }
}
