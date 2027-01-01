//! Lowers a `try` body and finds whether an error can leave the state from its end.
use super::model::StmtIr;

/// Lowers each statement of a `try` body. When a checkout is the last thing in it that can throw,
/// an error means that the checkout failed, so no handler starts with it held. Returns the body and
/// whether an error can come after that point; any other ending counts as one that can throw.
pub(super) fn lower_try_body<T>(
    stmts: impl IntoIterator<Item = T>,
    cannot_throw: impl Fn(&T) -> bool,
    mut lower: impl FnMut(T, &mut Vec<StmtIr>),
) -> (Vec<StmtIr>, bool) {
    let mut body = Vec::new();
    let mut end_can_throw = true;
    for stmt in stmts {
        let start = body.len();
        let inert = cannot_throw(&stmt);
        lower(stmt, &mut body);
        if !inert {
            end_can_throw = !ends_in_checkout(&body[start..]);
        }
    }
    (body, end_can_throw)
}

fn ends_in_checkout(stmt: &[StmtIr]) -> bool {
    let last = stmt
        .iter()
        .rfind(|part| !matches!(part, StmtIr::Copy { .. } | StmtIr::Return));
    matches!(
        last,
        Some(StmtIr::Acquire { .. } | StmtIr::OpenClosed { .. })
    )
}
