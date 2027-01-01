use std::path::Path;

pub(super) fn extract_fixture_suffixes(slash: &str) -> Vec<&str> {
    let mut hits: Vec<(usize, &str)> = Vec::new();
    for marker in ["test-cases/", "fixtures/"] {
        for (pos, _) in slash.match_indices(marker) {
            if pos == 0 || slash.as_bytes()[pos - 1] == b'/' {
                hits.push((pos, &slash[pos..]));
            }
        }
    }
    hits.sort_unstable_by_key(|(pos, _)| *pos);
    hits.into_iter().map(|(_, s)| s).collect()
}

pub(super) fn path_fixture_suffixes(path: &Path) -> impl Iterator<Item = &Path> {
    path.ancestors()
        .filter_map(move |dir| {
            let suffix = path.strip_prefix(dir).ok()?;
            (suffix.starts_with("fixtures") || suffix.starts_with("test-cases")).then_some(suffix)
        })
        .flat_map(Path::ancestors)
        .filter(|suffix| !suffix.as_os_str().is_empty())
}
