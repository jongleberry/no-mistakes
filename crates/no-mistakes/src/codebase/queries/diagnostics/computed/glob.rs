//! Whether the literal patterns of an unreadable `import.meta.glob` could match
//! a file. Only a proof that they cannot leaves the file out.

use crate::codebase::dependencies::extract::ComputedGlob;
use crate::codebase::dependencies::graph::{glob_alternatives, literal_glob_extension};
use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;

/// Without patterns, only the text of the call can narrow the matches.
pub(crate) fn may_load_glob(importer: &Path, glob: &ComputedGlob, target: &Path) -> bool {
    if glob.patterns.is_empty() {
        may_load(importer, &glob.specifier, target)
    } else {
        may_match(glob, target)
    }
}

fn may_match(glob: &ComputedGlob, target: &Path) -> bool {
    let mut alternatives = glob.patterns.iter().flat_map(|raw| glob_alternatives(raw));
    alternatives.any(|pattern| {
        if !extension_allows(&pattern, target) {
            return false;
        }
        // Vite scans a pattern that starts with `**` from the filesystem root,
        // so it is matched against the whole path.
        !glob.rooted
            || globset::GlobBuilder::new(&pattern)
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

/// Only a template that starts with a relative path narrows the targets. Any
/// other computed path (a variable, a concatenation, an alias) may name any file.
pub(crate) fn may_load(importer: &Path, specifier: &str, target: &Path) -> bool {
    let Some((fixed, _)) = specifier.split_once("${}") else {
        return true;
    };
    if !fixed.starts_with("./") && !fixed.starts_with("../") {
        return true;
    }
    let (folder, start) = fixed.rsplit_once('/').unwrap_or((fixed, ""));
    let base = importer.parent().unwrap_or(importer).join(folder);
    target
        .strip_prefix(normalize_path(&base))
        .is_ok_and(|rest| {
            rest.as_os_str()
                .as_encoded_bytes()
                .starts_with(start.as_bytes())
        })
}
