use super::Package;
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub(super) fn find_owner<'a>(
    path: &'a Path,
    target_owners: &'a FxHashMap<PathBuf, Option<PathBuf>>,
    crates: &FxHashMap<PathBuf, Package>,
) -> Option<&'a Path> {
    if let Some(owner) = target_owners.get(path) {
        return owner.as_deref();
    }
    path.ancestors()
        .find(|ancestor| crates.contains_key(*ancestor))
}
