/// How one array element participates in the glob's traversal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GlobArrayPattern {
    None,
    Include,
    Parameter,
    Exclusion,
    BasenameExclusion,
}
