use std::path::{Path, PathBuf};

pub(super) fn configured<'a>(value: &'a Option<Vec<String>>, defaults: &[&'a str]) -> Vec<&'a str> {
    value.as_ref().map_or_else(|| defaults.to_vec(), |values| {
        values.iter().map(String::as_str).collect()
    })
}

pub(super) fn remove_directory(package: &Path, directory: &Path, marker: &Path) -> Option<PathBuf> {
    let relative = directory.strip_prefix(package).ok()?;
    for ancestor in relative.ancestors() {
        if ancestor.ends_with(marker) {
            let mut base = ancestor.to_path_buf();
            for _ in marker.components() {
                base.pop();
            }
            return Some(package.join(base).join(relative.strip_prefix(ancestor).ok()?));
        }
    }
    None
}

pub(super) fn source_target(relative: &Path) -> Option<PathBuf> {
    let target = relative.iter().next()?.to_str()?;
    let stem = super::super::profiles::test_target_stem(target)?;
    Some(Path::new(stem).join(relative.strip_prefix(target).ok()?))
}
