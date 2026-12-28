use super::{bindings::SuiteUse, computed::SuiteOptions, project_base, UrlVisitor};
use oxc_ast::ast::CallExpression;

impl UrlVisitor<'_, '_> {
    // A pending receiver must be proven through the module graph. Give it
    // its own path so adjacent tests can use different fixture chains.
    pub(super) fn enter_page(&mut self, call: &CallExpression<'_>) -> bool {
        let Some(index) = crate::playwright_tests::callback_argument_index(call) else {
            return false;
        };
        let Some((page, pending)) = project_base::bound_page(
            call,
            &self.project_bindings,
            &self.test_bindings,
            self.scope,
            index,
            &self.fixture_writes,
        ) else {
            return false;
        };
        self.project_page = Some(page);
        let Some(id) = pending else { return false };
        self.suite_path.push(call.span.start);
        self.test_bindings.uses.push(SuiteUse {
            receiver: self.scope.symbol_name(id).to_owned(),
            registration: true,
            factory_receiver: false,
            static_options: false,
            native: false,
            bare_import: false,
            withheld: true,
            argument: SuiteOptions::Inherit,
            conditional: false,
            suite_path: self.suite_path.clone(),
            affected_statuses: Vec::new(),
            line: no_mistakes_ts_analysis::text::byte_offset_to_line(
                self.source,
                call.span.start as usize,
            ),
        });
        true
    }
}
