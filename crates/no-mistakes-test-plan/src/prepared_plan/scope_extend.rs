pub(super) fn extend_unique(
    seen: &mut PathSet,
    target: &mut Vec<PathBuf>,
    paths: impl IntoIterator<Item = PathBuf>,
) -> usize {
    let mut added = 0usize;
    for path in paths {
        if seen.insert(path.clone()) {
            target.push(path);
            added += 1;
        }
    }
    added
}

#[cfg(test)]
#[path = "scope/tests.rs"]
mod tests;
