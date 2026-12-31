//! Branches on whether a name is null, which decide whether it can hold a connection.
use super::model::StmtIr;

/// A condition that settles whether `name` is null.
pub(super) struct NullCheck {
    pub(super) name: String,
    /// Whether the condition is true when the name has a value.
    pub(super) true_when_set: bool,
}

/// Lowers a branch whose first arm runs when `check` is true and the others when it is false.
/// Where the name is null, it holds nothing.
pub(super) fn push_branch(
    check: Option<NullCheck>,
    mut arms: Vec<Vec<StmtIr>>,
    mut exhaustive: bool,
    out: &mut Vec<StmtIr>,
) {
    if let Some(check) = check {
        if check.true_when_set && !exhaustive {
            arms.push(Vec::new());
            exhaustive = true;
        }
        for (idx, arm) in arms.iter_mut().enumerate() {
            if (idx == 0) != check.true_when_set {
                let handle = check.name.clone();
                arm.insert(0, StmtIr::Absent { handle });
            }
        }
    }
    out.push(StmtIr::Branch { arms, exhaustive });
}
