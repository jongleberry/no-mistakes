use std::collections::{BTreeMap, BTreeSet};

/// What a Rust file says about names whose file cannot be read off directly: the
/// names it calls on values, the members of its inherent `impl` blocks, and the
/// names it writes on a path into a dependency.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RustMembers {
    pub method_calls: BTreeSet<String>,
    /// `(member, type)` pairs.
    pub impl_members: BTreeSet<(String, String)>,
    /// Every dotted path written, also inside macros.
    pub paths: BTreeSet<String>,
    /// `Type.member` where the type is written as another word, such as `Self`.
    pub type_paths: BTreeSet<String>,
    /// Names after the first segment of a path that starts in a dependency.
    pub dependency_names: BTreeSet<String>,
    /// For each name, what it is written after, with `use` names read: the
    /// `Ledger` of `Ledger::new`, also under an alias.
    pub written_after: BTreeMap<String, BTreeSet<String>>,
}
