//! Whether an interpolation is part of the name written against it.
use super::TemplateHole;

/// What every value of a known fragment has in common.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FragmentEdges {
    /// Each value is empty or starts with whitespace.
    pub opens_apart: bool,
    /// Each value is empty or ends with whitespace.
    pub closes_apart: bool,
    /// Some value is empty.
    pub may_be_empty: bool,
    /// Every value is empty.
    pub empty: bool,
}

/// Whether the text of `hole` can continue the name before it or start the
/// name after it.
pub(super) fn glued(hole: &TemplateHole, before: Option<char>, after: Option<char>) -> bool {
    let name = |next: Option<char>| {
        next.is_some_and(|next| next.is_alphanumeric() || next == '_' || next == '$')
    };
    let (before, after) = (name(before), name(after));
    if !hole.known_fragment {
        return before || after;
    }
    let edges = hole.edges;
    // Empty text joins the two sides, which a line break here would undo.
    let joined = before && after && edges.may_be_empty && !(edges.empty && hole.newlines == 0);
    (before && !edges.opens_apart) || (after && !edges.closes_apart) || joined
}
