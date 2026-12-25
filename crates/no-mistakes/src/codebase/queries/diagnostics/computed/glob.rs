//! Whether the literal patterns of an unreadable `import.meta.glob` could match
//! a file. Only a proof that they cannot leaves the file out.

use crate::codebase::dependencies::extract::ComputedGlob;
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
    let name = pattern.rsplit_once('/').map_or(pattern, |(_, name)| name);
    let Some((_, extension)) = name.rsplit_once('.') else {
        return true;
    };
    if extension.is_empty() || !extension.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return true;
    }
    target
        .extension()
        .is_some_and(|actual| actual.as_encoded_bytes() == extension.as_bytes())
}
