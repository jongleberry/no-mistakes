//! Whether the literal patterns of an unreadable `import.meta.glob` could match
//! a file. Only a proof that they cannot leaves the file out.

use crate::codebase::dependencies::extract::ComputedGlob;
use crate::codebase::dependencies::graph::literal_glob_extension;
use std::path::Path;

pub(super) fn may_match(glob: &ComputedGlob, target: &Path) -> bool {
    glob.patterns.iter().any(|pattern| {
        if !extension_allows(pattern, target) {
            return false;
        }
        // Vite scans a pattern that starts with `**` from the filesystem root,
        // so it is matched against the whole path.
        !glob.rooted
            || globset::GlobBuilder::new(pattern)
                .literal_separator(true)
                .build()
                .map_or(true, |built| built.compile_matcher().is_match(target))
    })
}

/// A pattern that ends in a literal extension matches only that extension.
fn extension_allows(pattern: &str, target: &Path) -> bool {
    literal_glob_extension(pattern).is_none_or(|extension| {
        target
            .extension()
            .is_some_and(|actual| actual.as_encoded_bytes() == extension.as_bytes())
    })
}
