use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

fn counts() -> &'static Mutex<BTreeMap<PathBuf, usize>> {
    static COUNTS: OnceLock<Mutex<BTreeMap<PathBuf, usize>>> = OnceLock::new();
    COUNTS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

#[cfg(test)]
pub(super) fn begin(root: &Path) {
    counts()
        .lock()
        .expect("inventory index count lock")
        .insert(root.to_path_buf(), 0);
}

pub(super) fn record(root: &Path) {
    if let Some(count) = counts()
        .lock()
        .expect("inventory index count lock")
        .get_mut(root)
    {
        *count += 1;
    }
}

#[cfg(test)]
pub(super) fn finish(root: &Path) -> usize {
    counts()
        .lock()
        .expect("inventory index count lock")
        .remove(root)
        .expect("Dotnet inventory index count was not started")
}
