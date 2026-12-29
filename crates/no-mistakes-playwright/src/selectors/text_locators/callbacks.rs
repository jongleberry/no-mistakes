use super::{playwright_tests, CallExpression, PlaywrightTextLocatorVisitor, Registration, Visit};

impl PlaywrightTextLocatorVisitor<'_> {
    pub(super) fn visit_playwright_callback(
        &mut self,
        call: &CallExpression<'_>,
        callback_index: usize,
        callback_status: playwright_tests::TestStatus,
        registration: Option<&Registration>,
    ) {
        if let Some(describe) = registration
            .filter(|reg| reg.suite())
            .and_then(|_| Registration::name(call))
            .or_else(|| playwright_tests::describe_name(call))
        {
            self.describe_stack.push(describe);
            self.visit_callback_arguments(call, callback_index, callback_status);
            self.describe_stack.pop();
            return;
        }
        if self.pending_owner == Some(call.span.start) {
            self.visit_callback_arguments(call, callback_index, callback_status);
            return;
        }
        let test_name = Registration::name(call);
        let previous_test_name = self.current_test_name.clone();
        let previous_scope = self.current_scope;
        self.current_test_name = test_name;
        self.current_scope = playwright_tests::TestOccurrenceScope::Test;
        self.visit_callback_arguments(call, callback_index, callback_status);
        self.current_test_name = previous_test_name;
        self.current_scope = previous_scope;
    }

    pub(super) fn visit_hook_callback(
        &mut self,
        call: &CallExpression<'_>,
        callback_index: usize,
        hook_kind: playwright_tests::HookKind,
    ) {
        if self.pending_owner == Some(call.span.start) {
            self.visit_argument(&call.arguments[callback_index]);
            return;
        }
        let previous_scope = self.current_scope;
        self.current_scope = match hook_kind {
            playwright_tests::HookKind::Setup => playwright_tests::TestOccurrenceScope::Hook,
            playwright_tests::HookKind::Teardown => {
                playwright_tests::TestOccurrenceScope::TeardownHook
            }
        };
        self.visit_argument(&call.arguments[callback_index]);
        self.current_scope = previous_scope;
    }

    fn visit_callback_arguments(
        &mut self,
        call: &CallExpression<'_>,
        callback_index: usize,
        callback_status: playwright_tests::TestStatus,
    ) {
        for (index, argument) in call.arguments.iter().enumerate() {
            if index == callback_index {
                self.with_status(callback_status, |visitor| {
                    visitor.with_annotation_scope(|visitor| visitor.visit_argument(argument));
                });
            } else {
                self.visit_argument(argument);
            }
        }
    }

    pub(super) fn with_status(
        &mut self,
        status: playwright_tests::TestStatus,
        visit: impl FnOnce(&mut Self),
    ) {
        let previous = self.status;
        self.status = previous.merge(status);
        visit(self);
        self.status = previous;
    }

    fn with_annotation_scope(&mut self, visit: impl FnOnce(&mut Self)) {
        let previous = self.annotation_status;
        self.annotation_status = playwright_tests::TestStatus::Active;
        visit(self);
        self.annotation_status = previous;
    }
}
