//! Whether an error can leave an expression that lowers to nothing the flow engine follows.
use super::model::StmtIr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Effect {
    /// Nothing in it can fail, such as a name or a literal.
    None,
    /// It can fail, such as `await task`.
    Throws,
    /// It runs code that may or may not fail, such as a property read.
    Undecided,
}

/// Adds the effect of the expression that was lowered to `out[start..]`. A call in it already
/// counts as able to throw.
pub(super) fn note_effect(effect: Effect, start: usize, out: &mut Vec<StmtIr>) {
    let mut only_binds = true;
    let mut noted = false;
    for stmt in &out[start..] {
        match stmt {
            StmtIr::Copy { .. } | StmtIr::Clobber { .. } | StmtIr::NonPool { .. } => {}
            StmtIr::Undecided => noted = true,
            _ => only_binds = false,
        }
    }
    match effect {
        Effect::Throws if only_binds => out.insert(start, StmtIr::MayThrow),
        Effect::Undecided if only_binds && !noted => out.insert(start, StmtIr::Undecided),
        _ => {}
    }
}
