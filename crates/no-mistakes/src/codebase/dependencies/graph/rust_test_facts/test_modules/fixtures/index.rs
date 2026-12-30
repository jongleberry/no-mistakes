use super::super::compiled::fixture_path;
use crate::codebase::dependencies::graph::LinkedInputs;
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

type SuffixIndex<'a> = FxHashMap<String, Vec<&'a Path>>;
type DirectoryIndex<'a> = FxHashMap<PathBuf, Vec<&'a Path>>;

pub(super) struct FixtureIndex<'a> {
    suffixes: SuffixIndex<'a>,
    directories: DirectoryIndex<'a>,
    links: Option<&'a LinkedInputs>,
    link_prefixes: SuffixIndex<'a>,
}

pub(super) fn build_fixture_indexes<'a>(
    root: &Path,
    files: &'a [PathBuf],
    links: Option<&'a LinkedInputs>,
) -> FixtureIndex<'a> {
    let mut suffix_index: SuffixIndex<'a> = fx_map();
    let mut dir_index: DirectoryIndex<'a> = fx_map();
    let mut index = |path: &Path, file: &'a Path| {
        // Checkout ancestors are outside the analyzed inventory.
        let Ok(relative) = path.strip_prefix(root) else {
            return;
        };
        let slash = no_mistakes_invocation::RepoPath::slash_portable_display(relative);
        let suffixes = extract_fixture_suffixes(&slash);
        let Some(&outermost) = suffixes.first() else {
            return;
        };
        if path != file {
            dir_index.entry(path.to_owned()).or_default().push(file);
        }
        for rel in suffixes {
            suffix_index.entry(rel.to_string()).or_default().push(file);
            let mut cur_rel = rel;
            while let Some((dir_rel, _)) = cur_rel.rsplit_once('/') {
                suffix_index
                    .entry(dir_rel.to_string())
                    .or_default()
                    .push(file);
                cur_rel = dir_rel;
            }
        }
        // A nested fixture root still belongs to every enclosing directory.
        let mut cur_rel = outermost;
        let mut cur_abs = path.parent();
        while let Some(((dir_rel, _), abs_dir)) = cur_rel.rsplit_once('/').zip(cur_abs) {
            dir_index
                .entry(abs_dir.to_path_buf())
                .or_default()
                .push(file);
            cur_abs = abs_dir.parent();
            cur_rel = dir_rel;
        }
    };
    for file in files {
        index(file, file);
    }
    let links = links.filter(|links| !links.directory_links.is_empty());
    let mut link_prefixes: SuffixIndex<'a> = fx_map();
    if let Some(links) = links {
        for link in &links.directory_links {
            let relative = link.strip_prefix(root).unwrap_or(link);
            let slash = no_mistakes_invocation::RepoPath::slash_portable_display(relative);
            // Include the fixture root itself when it is the directory link.
            for suffix in extract_fixture_suffixes(&format!("{slash}/")) {
                link_prefixes
                    .entry(suffix.trim_end_matches('/').to_owned())
                    .or_default()
                    .push(link);
            }
        }
        let targets: FxHashSet<_> = links
            .directory_links
            .iter()
            .filter_map(|link| links.links.get(link).map(PathBuf::as_path))
            .collect();
        // Index logical fixture names against physical inventory nodes. The
        // shared alias walk bounds cycles and honors skipped directories.
        for file in files
            .iter()
            .filter(|file| file.ancestors().skip(1).any(|dir| targets.contains(dir)))
        {
            for alias in links.directory_aliases(file) {
                index(&alias, file);
                // Retargeting any traversed directory changes the same reads.
                links.project_walk(&alias, false, |link| index(&alias, link));
            }
        }
        // The inventory also contains the link itself. Keep that dependency
        // when a directory read expands to the linked children.
        for file in files
            .iter()
            .filter(|file| links.directory_links.contains(file.as_path()))
        {
            if let Some(children) = dir_index.get_mut(file) {
                children.push(file);
            }
        }
    }
    FixtureIndex {
        suffixes: suffix_index,
        directories: dir_index,
        links,
        link_prefixes,
    }
}

fn extract_fixture_suffixes(slash: &str) -> Vec<&str> {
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

// The link is a dependency of the read even if retargeting removed its
// destination. Keep ordinary resolution as well, including suffix matches.
pub(super) fn resolve_fixture_spec<'a>(
    file: &Path,
    owner: &Path,
    spec: &str,
    index: &'a FixtureIndex<'a>,
    files: &'a FxHashMap<&'a Path, ()>,
) -> impl Iterator<Item = &'a Path> {
    let hits = fixture_hits(
        file,
        owner,
        spec,
        &index.suffixes,
        &index.directories,
        files,
    );
    let mut followed = Vec::new();
    if let Some(links) = index.links {
        let mut visit = |path: &Path| {
            links.project_walk(path, false, |link| followed.push(link));
        };
        if let Some(rel) = spec.strip_prefix("repo:") {
            for prefix in Path::new(rel).ancestors() {
                let key = no_mistakes_invocation::RepoPath::slash_portable_display(prefix);
                for link in index.link_prefixes.get(&key).into_iter().flatten() {
                    visit(&link.join(Path::new(rel).strip_prefix(prefix).unwrap()));
                }
            }
        } else if let Some(path) = fixture_path(file, owner, spec) {
            visit(&path);
        }
    }
    hits.iter().copied().chain(followed)
}

fn fixture_hits<'a>(
    file: &Path,
    owner: &Path,
    spec: &str,
    suffix_index: &'a SuffixIndex<'a>,
    dir_index: &'a DirectoryIndex<'a>,
    all_file_set: &'a FxHashMap<&'a Path, ()>,
) -> &'a [&'a Path] {
    if let Some(repo_rel) = spec.strip_prefix("repo:") {
        let trimmed = repo_rel.trim_end_matches('/');
        return suffix_index
            .get(trimmed)
            .map(Vec::as_slice)
            .unwrap_or_default();
    }
    let Some(abs) = fixture_path(file, owner, spec) else {
        return &[];
    };
    if let Some(dir_hits) = dir_index.get(&abs) {
        return dir_hits;
    }
    if let Some((path, _)) = all_file_set.get_key_value(abs.as_path()) {
        return std::slice::from_ref(path);
    }
    let slash = no_mistakes_invocation::RepoPath::slash_portable_display(&abs);
    for sfx in extract_fixture_suffixes(&slash).into_iter().rev() {
        if sfx.split('/').count() >= 2 {
            if let Some(hits) = suffix_index.get(sfx) {
                return hits;
            }
        }
    }
    &[]
}
