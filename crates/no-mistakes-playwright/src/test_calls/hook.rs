use super::callback_argument_index;
use crate::ast;
use oxc_ast::ast::CallExpression;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HookKind {
    Setup,
    Teardown,
}

pub fn hook_callback(call: &CallExpression<'_>) -> Option<(usize, HookKind)> {
    let path = ast::expression_path(&call.callee)?;
    if !matches!(path.first().map(String::as_str), Some("test")) {
        return None;
    }
    classify(call, &path)
}

pub(super) fn classify(call: &CallExpression<'_>, path: &[String]) -> Option<(usize, HookKind)> {
    let kind = if path
        .iter()
        .any(|part| matches!(part.as_str(), "beforeEach" | "beforeAll"))
    {
        HookKind::Setup
    } else if path
        .iter()
        .any(|part| matches!(part.as_str(), "afterEach" | "afterAll"))
    {
        HookKind::Teardown
    } else {
        return None;
    };
    callback_argument_index(call).map(|index| (index, kind))
}
