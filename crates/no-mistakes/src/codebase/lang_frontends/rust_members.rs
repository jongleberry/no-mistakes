use crate::fx::FxHashSet;

/// What a Rust file says about names whose file cannot be read off directly: the
/// names it calls on values, the members of its inherent `impl` blocks, and the
/// names it writes on a path into a dependency. Flat sorted vectors avoid nested
/// per-file hash tables across thousands of Rust files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RustMembers {
    pub named_items: Vec<(std::path::PathBuf, String)>,
    /// True when every exportable item-level and inherent `impl` name is indexed.
    /// False for parse fallback or when syntax can introduce unindexed names
    /// (non-doc attributes, macros, `pub use`, trait `impl`s, or public `enum`
    /// variants and `trait` items).
    pub exports_complete: bool,
    pub method_calls: FxHashSet<String>,
    /// Sorted `(member, owner)` pairs for inherent `pub` impl members.
    pub impl_members: Vec<(String, String)>,
    /// Sorted `(original, renamed)` pairs from `use … as`.
    pub renames: Vec<(String, String)>,
    /// Sorted names after the first segment of a path that starts in a dependency.
    pub dependency_names: Vec<String>,
    /// Sorted names that a `use` takes, and those after the first segment of a non-dependency path.
    pub local_names: Vec<String>,
    /// Sorted `(member, owner)` pairs with `use` names expanded.
    pub written_after: Vec<(String, String)>,
}

impl RustMembers {
    pub(crate) fn has_impl_member(&self, name: &str) -> bool {
        has_pair_key(&self.impl_members, name)
    }

    pub(crate) fn impl_owners<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> + 'a {
        pair_values(&self.impl_members, name)
    }

    pub(crate) fn renamed_to<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> + 'a {
        pair_values(&self.renames, name)
    }

    pub(crate) fn has_written_after(&self, name: &str) -> bool {
        has_pair_key(&self.written_after, name)
    }

    pub(crate) fn is_written_after(&self, name: &str, owner: &str) -> bool {
        self.written_after
            .binary_search_by(|(k, v)| k.as_str().cmp(name).then_with(|| v.as_str().cmp(owner)))
            .is_ok()
    }

    pub(crate) fn has_dependency_name(&self, name: &str) -> bool {
        self.dependency_names
            .binary_search_by(|item| item.as_str().cmp(name))
            .is_ok()
    }

    pub(crate) fn has_local_name(&self, name: &str) -> bool {
        self.local_names
            .binary_search_by(|item| item.as_str().cmp(name))
            .is_ok()
    }
}

fn has_pair_key(pairs: &[(String, String)], key: &str) -> bool {
    pairs.binary_search_by(|(k, _)| k.as_str().cmp(key)).is_ok()
}

fn pair_values<'a>(pairs: &'a [(String, String)], key: &str) -> impl Iterator<Item = &'a str> + 'a {
    let start = pairs.partition_point(|(k, _)| k.as_str() < key);
    let end = start + pairs[start..].partition_point(|(k, _)| k.as_str() == key);
    pairs[start..end].iter().map(|(_, v)| v.as_str())
}
