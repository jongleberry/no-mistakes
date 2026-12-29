use super::bindings::Receivers;
use super::fixture_writes::Writes;
use super::project_base;
use super::UrlVisitor;
use crate::playwright_tests::registration::Registration;
use oxc_ast::ast::CallExpression;
use oxc_semantic::Scoping;

/// An imported fixture has the receiver shape of a test registration, but the
/// module graph has not proved it yet. Use the same page proof as URL
/// extraction so unrelated imported receivers keep their own meaning.
pub(super) fn pending_test(
    call: &CallExpression<'_>,
    project: &Receivers,
    suite: &Receivers,
    scope: &Scoping,
    writes: &Writes,
) -> bool {
    let Some(index) = crate::playwright_tests::callback_argument_index(call) else {
        return false;
    };
    project_base::bound_page(call, project, suite, scope, index, writes)
        .is_some_and(|(_, pending)| pending.is_some())
}

pub(super) fn registration(
    visitor: &UrlVisitor<'_, '_>,
    call: &CallExpression<'_>,
) -> Option<Registration> {
    (project_base::project_test(call, &visitor.test_bindings, visitor.scope)
        || pending_test(
            call,
            &visitor.project_bindings,
            &visitor.test_bindings,
            visitor.scope,
            &visitor.fixture_writes,
        ))
    .then(|| Registration::bound(call))
    .flatten()
}
