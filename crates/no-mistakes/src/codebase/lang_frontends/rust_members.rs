#[path = "rust_items.rs"]
pub(crate) mod items;
use crate::fx::FxHashSet;

/// What a Rust file says about names whose file cannot be read off directly: the
/// names it calls on values, the members of its inherent `impl` blocks, and the
/// names it writes on a path into a dependency. Flat sorted vectors avoid nested
/// per-file hash tables across thousands of Rust files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct RustMembers {
    /// True when ordinary module resolution mounted this file in a target tree.
    pub mounted: bool,
    pub items: items::Items,
    /// Candidate implementations behind an alias cycle without a concrete owner.
    pub uncertain_items: Vec<(std::path::PathBuf, String)>,
    /// Sorted `(target_file, item_name)` pairs resolved through the module tree.
    pub named_items: Vec<(std::path::PathBuf, String)>,
    /// Sorted `(source_file, original_name, exported_name)` tuples for `pub use`
    /// items that this file only re-exports without referencing otherwise.
    pub pure_reexports: Vec<(std::path::PathBuf, String, String)>,
    /// True when every exportable item-level and inherent `impl` name is indexed.
    /// False for parse fallback or when syntax can introduce unindexed names
    /// (non-doc attributes, macros, `pub use`, trait `impl`s, or public `enum`
    /// variants and `trait` items).
    pub exports_complete: bool,
    pub method_calls: FxHashSet<String>,
    /// Sorted `(member, owner)` pairs for inherent `pub` impl members.
    pub impl_members: Vec<(String, String)>,
    /// Sorted names of non-private inherent `fn` methods taking a `self` receiver.
    pub impl_methods: Vec<String>,
    /// Private and trait receivers are warning candidates only, never export evidence.
    pub hidden_receivers: FxHashSet<String>,
    /// Sorted identifiers appearing inside macro bodies/calls or custom attributes
    /// whose syntax is not fully resolved as paths.
    pub opaque_refs: Vec<String>,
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
    pub(crate) fn has_named_item(&self, target: &std::path::Path, name: &str) -> bool {
        self.named_items
            .binary_search_by(|(p, n)| p.as_path().cmp(target).then_with(|| n.as_str().cmp(name)))
            .is_ok()
    }

    pub(crate) fn pure_reexport_aliases<'a>(
        &'a self,
        source: &'a std::path::Path,
        orig: &'a str,
    ) -> impl Iterator<Item = &'a str> + 'a {
        let start = self.pure_reexports.partition_point(|(p, o, _)| {
            p.as_path().cmp(source).then_with(|| o.as_str().cmp(orig)) == std::cmp::Ordering::Less
        });
        let end = start
            + self.pure_reexports[start..]
                .partition_point(|(p, o, _)| p.as_path() == source && o.as_str() == orig);
        self.pure_reexports[start..end]
            .iter()
            .map(|(_, _, alias)| alias.as_str())
    }

    pub(crate) fn has_impl_member(&self, name: &str) -> bool {
        has_pair_key(&self.impl_members, name)
    }

    pub(crate) fn has_impl_method(&self, name: &str) -> bool {
        self.impl_methods
            .binary_search_by(|item| item.as_str().cmp(name))
            .is_ok()
    }

    pub(crate) fn has_opaque_ref(&self, name: &str) -> bool {
        self.opaque_refs
            .binary_search_by(|item| item.as_str().cmp(name))
            .is_ok()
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
