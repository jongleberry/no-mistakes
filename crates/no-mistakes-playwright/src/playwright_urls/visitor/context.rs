use super::UrlVisitor;
use crate::playwright_tests;
use no_mistakes_ts_analysis::text::byte_offset_to_line;
use oxc_ast::ast::CallExpression;

use crate::test_calls::registration::Registration;
impl<'a> UrlVisitor<'a, '_> {
    pub(super) fn visit_test_callback_call(
        &mut self,
        call: &CallExpression<'a>,
        registration: Option<&Registration>,
    ) -> bool {
        let Some((index, status)) = registration
            .and_then(|reg| reg.callback(call, self.annotation_status))
            .or_else(|| playwright_tests::test_callback_traversal(call, self.annotation_status))
        else {
            return false;
        };
        let describe = match registration {
            Some(reg) if reg.suite() => Registration::name(call),
            _ => playwright_tests::describe_name(call),
        };
        if let Some(name) = describe {
            self.describe_stack.push(name);
            self.visit_callback_arguments(call, index, status);
            self.describe_stack.pop();
        } else if self.pending_owner() == Some(call.span.start) {
            // The linker will apply the title only if this is a test.
            self.visit_callback_arguments(call, index, status);
        } else {
            let previous = std::mem::replace(&mut self.current_test_name, Registration::name(call));
            self.with_scope(playwright_tests::TestOccurrenceScope::Test, |visitor| {
                visitor.visit_callback_arguments(call, index, status);
            });
            self.current_test_name = previous;
        }
        true
    }

    pub(super) fn insert(&mut self, value: String, byte_offset: u32) {
        self.insert_for(value, byte_offset, self.pending_owner());
    }

    pub(super) fn insert_for(&mut self, value: String, byte_offset: u32, owner: Option<u32>) {
        self.urls.push(playwright_tests::TestOccurrence {
            suite_path: self.occurrence_path(owner),
            value,
            status: self.status.merge(self.annotation_status),
            scope: self.current_scope,
            test_name: self.current_test_name.clone(),
            describe_path: self.describe_stack.clone(),
            line: byte_offset_to_line(self.source, byte_offset as usize),
        });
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

    pub(super) fn with_annotation_scope(&mut self, visit: impl FnOnce(&mut Self)) {
        let previous = self.annotation_status;
        self.annotation_status = playwright_tests::TestStatus::Active;
        visit(self);
        self.annotation_status = previous;
    }

    pub(super) fn with_scope(
        &mut self,
        scope: playwright_tests::TestOccurrenceScope,
        visit: impl FnOnce(&mut Self),
    ) {
        let previous = self.current_scope;
        self.current_scope = scope;
        visit(self);
        self.current_scope = previous;
    }

    pub(super) fn apply_annotation(&mut self, status: playwright_tests::TestStatus) {
        let status = playwright_tests::merge_annotation_status(self.status, status);
        self.annotation_status =
            playwright_tests::merge_annotation_status(self.annotation_status, status);
    }
}
