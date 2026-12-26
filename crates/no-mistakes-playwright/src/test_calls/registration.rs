use super::{
    first_string_arg, is_non_runnable_path, is_playwright_test_path,
    non_runnable_annotation_status, non_runnable_callback_status, TestStatus,
};
use oxc_ast::ast::CallExpression;

pub(super) fn status(call: &CallExpression<'_>, path: &[String]) -> Option<TestStatus> {
    if !is_playwright_test_path(path) {
        return None;
    }
    if is_non_runnable_path(path) {
        return non_runnable_callback_status(call, path);
    }
    Some(TestStatus::Active)
}

/// Normalize only receivers verified by the URL visitor's symbol table.
pub(crate) struct Registration(Vec<String>);

impl Registration {
    pub(crate) fn bound(call: &CallExpression<'_>) -> Option<Self> {
        let mut path = crate::ast::expression_path(&call.callee)?;
        if path.get(1).is_some_and(|name| name == "test") {
            path.remove(0);
        } else {
            "test".clone_into(path.first_mut()?);
        }
        Some(Self(path))
    }

    pub(crate) fn callback(
        &self,
        call: &CallExpression<'_>,
        annotation: TestStatus,
    ) -> Option<(usize, TestStatus)> {
        Some((
            super::callback_argument_index(call)?,
            status(call, &self.0)?.merge(annotation),
        ))
    }

    pub(crate) fn annotation(&self, call: &CallExpression<'_>) -> Option<TestStatus> {
        if !is_non_runnable_path(&self.0) {
            return None;
        }
        non_runnable_annotation_status(call, &self.0)
    }

    pub(crate) fn hook(&self, call: &CallExpression<'_>) -> Option<(usize, super::HookKind)> {
        super::hook::classify(call, &self.0)
    }

    pub(crate) fn suite(&self) -> bool {
        self.0.iter().any(|part| part == "describe")
    }

    pub(crate) fn name(call: &CallExpression<'_>) -> Option<String> {
        call.arguments.first().and_then(first_string_arg)
    }
}
