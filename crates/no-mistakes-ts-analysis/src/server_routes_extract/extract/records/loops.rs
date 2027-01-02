use super::super::const_strings::Values;
use super::{CallExpression, Framework, ServerRouteVisitor};
use oxc_ast::ast::Argument;

impl ServerRouteVisitor<'_> {
    pub(super) fn direct_iteration(
        &mut self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
        framework: Framework,
    ) -> bool {
        let [arg, _, ..] = call.arguments.as_slice() else {
            return false;
        };
        if framework == Framework::Heuristic && !matches!(binding, "app" | "router" | "server") {
            return false;
        }
        self.iteration_routes(call, binding, method, arg)
    }
    pub(super) fn iteration_routes(
        &mut self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
        arg: &Argument<'_>,
    ) -> bool {
        match self.const_strings.iteration(arg) {
            None => return false,
            Some(Values::Known(paths)) => {
                for path in paths {
                    self.push_route(call, binding, method, &path);
                }
            }
            Some(Values::Import(path)) => {
                let site = self.route_site(call, self.const_strings.receiver(binding), method, "");
                self.facts.loop_paths.push((path, site));
            }
            Some(Values::Unknown) => {
                self.warn_route(call.span.start, "Cannot resolve route iteration paths");
            }
        }
        true
    }
}
