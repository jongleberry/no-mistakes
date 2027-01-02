use super::UrlVisitor;
use crate::playwright_urls::callee::{helper_arguments, NavigationHelper};
use crate::playwright_urls::literals::argument_candidate_literals;
use oxc_ast::ast::CallExpression;

impl<'a> UrlVisitor<'a, '_> {
    pub(super) fn helper_urls(&mut self, call: &CallExpression<'a>, helper: NavigationHelper<'_>) {
        for argument in helper_arguments(call, helper) {
            let urls = argument_candidate_literals(
                argument,
                self.source,
                self.static_zero_arg_paths,
                &Default::default(),
            );
            if !urls.is_empty() {
                for url in urls {
                    self.insert(url, call.span.start);
                }
                break;
            }
        }
    }
}
