use super::{relative_slash_path, BTreeSet, ExtractedSet, Path, PathBuf, Regex, Result, SetSpec};

pub use no_mistakes_rule_kernel::finite_set::PATH_REGEX_CAPTURE;

pub fn extract_path_regex_set(
    root: &Path,
    spec: &SetSpec,
    files: &[PathBuf],
    target_roots: &[PathBuf],
) -> Result<ExtractedSet> {
    let regex = Regex::new(&spec.pattern)?;
    let mut values = BTreeSet::new();
    for file in files {
        for rel in relative_paths_for_matching(root, file, target_roots) {
            let Some(captures) = regex.captures(&rel) else {
                continue;
            };
            let capture = match captures.name("value") {
                Some(capture) => Some(capture),
                None => captures.get(1),
            };
            if let Some(capture) = capture {
                values.insert(capture.as_str().to_string());
            }
        }
    }
    Ok(ExtractedSet {
        line: 1,
        file: match spec.file.is_empty() {
            true => ".".to_string(),
            false => spec.file.clone(),
        },
        values,
        issues: Vec::new(),
    })
}

fn relative_paths_for_matching(root: &Path, file: &Path, target_roots: &[PathBuf]) -> Vec<String> {
    let mut paths = Vec::new();
    for target_root in target_roots {
        if file.starts_with(target_root) {
            paths.push(relative_slash_path(target_root, file));
        }
    }
    let repo_rel = relative_slash_path(root, file);
    if !paths.contains(&repo_rel) {
        paths.push(repo_rel);
    }
    paths
}
