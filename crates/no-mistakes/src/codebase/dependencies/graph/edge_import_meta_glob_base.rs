use no_mistakes_rule_kernel::paths::split_glob_directory;
use no_mistakes_ts_facts::glob_braces::expand_braces;

fn glob_tsconfig<'a>(inputs: &'a GraphEdgeBuildInputs<'_>, importer: &Path) -> &'a TsConfig {
    inputs
        .tsconfig_catalog
        .map(|catalog| catalog.config_for(importer))
        .unwrap_or(inputs.tsconfig)
}

/// Alias patterns or bases of a glob that no tsconfig `paths` entry names.
/// Extraction keeps them as a fact apart from computed imports so a resolvable
/// alias glob stays an ordinary import; only these are unknown.
fn unresolved_alias_inputs(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    glob: &no_mistakes_ts_facts::extract::ImportMetaGlob,
) -> Vec<(String, u32)> {
    let tsconfig = glob_tsconfig(inputs, importer);
    glob.alias_inputs
        .iter()
        .filter(|input| expand_alias_glob(tsconfig, input.strip_prefix('!').unwrap_or(input)).is_none())
        .map(|input| (input.clone(), glob.line))
        .collect()
}

fn resolve_glob_base(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    tsconfig: &TsConfig,
    base: &str,
) -> Option<std::path::PathBuf> {
    let path = if let Some(relative) = base.strip_prefix('/') {
        glob_project_root(inputs, importer).join(relative)
    } else if base.starts_with("./") || base.starts_with("../") {
        importer.parent()?.join(base)
    } else {
        let (root, expanded) = expand_alias_glob(tsconfig, base)?.into_iter().next()?;
        no_mistakes_invocation::RepoPath::resolve_os_path(&root, &expanded)
    };
    Some(crate::codebase::ts_resolver::normalize_path(&path))
}

fn expand_glob_pattern(
    inputs: &GraphEdgeBuildInputs<'_>,
    importer: &Path,
    directory: &Path,
    tsconfig: &TsConfig,
    pattern: &str,
) -> Option<Vec<(std::path::PathBuf, String)>> {
    if let Some(rest) = pattern.strip_prefix('/') {
        Some(vec![(
            glob_project_root(inputs, importer).to_owned(),
            rest.to_owned(),
        )])
    } else if pattern.starts_with("./") || pattern.starts_with("../") {
        Some(vec![(directory.to_owned(), pattern.to_owned())])
    } else {
        expand_alias_glob(tsconfig, pattern)
    }
}

/// The directory picomatch's `scan` reports for a positive pattern: the
/// literal leading directories, one level up when its name holds a dot.
fn scan_base(base: &Path, rest: &str) -> std::path::PathBuf {
    let mut dir = base.to_owned();
    let mut segments = rest.split('/').peekable();
    while let Some(segment) = segments.next() {
        if segments.peek().is_none() || segment.contains(['*', '?', '[', '{', '(', '\\']) {
            break;
        }
        dir.push(segment);
    }
    if dir
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().contains(&b'.'))
    {
        dir.pop();
    }
    dir
}

/// The deepest directory shared by every base; the filesystem root when none.
fn common_ancestor(bases: &[std::path::PathBuf]) -> Option<std::path::PathBuf> {
    let (first, others) = bases.split_first()?;
    let mut shared: Vec<_> = first.components().collect();
    for base in others {
        let same = shared
            .iter()
            .zip(base.components())
            .take_while(|(a, b)| *a == b)
            .count();
        shared.truncate(same);
    }
    Some(if shared.is_empty() {
        "/".into()
    } else {
        shared.iter().collect()
    })
}

/// The folders before the `*` of a `paths` target, and the rest. TypeScript has no
/// other wildcard, so those folders are literal, as Vite treats them.
fn split_alias_target(target: &str) -> (&str, &str) {
    let literal = target.find('*').map_or(target, |star| &target[..star]);
    target.split_at(literal.rfind('/').map_or(0, |end| end + 1))
}

fn expand_alias_glob(
    tsconfig: &TsConfig,
    pattern: &str,
) -> Option<Vec<(std::path::PathBuf, String)>> {
    let mut best: Option<(usize, Vec<(&str, String)>)> = None;
    for (alias, targets) in &tsconfig.paths {
        let matched = if let Some((prefix, suffix)) = alias.split_once('*') {
            pattern
                .strip_prefix(prefix)
                .and_then(|rest| rest.strip_suffix(suffix))
                .map(|mid| {
                    (
                        prefix.len(),
                        targets
                            .iter()
                            .map(|target| split_alias_target(target))
                            .map(|(directory, name)| (directory, name.replacen('*', mid, 1)))
                            .collect(),
                    )
                })
        } else if pattern == alias {
            let targets = targets.iter().map(|target| split_alias_target(target));
            Some((
                usize::MAX,
                targets.map(|(directory, name)| (directory, name.to_owned())).collect(),
            ))
        } else {
            None
        };
        if let Some((score, expanded)) = matched {
            if best.as_ref().is_none_or(|(prev, _)| score > *prev) {
                best = Some((score, expanded));
            }
        }
    }
    let anchor = tsconfig.base_url.as_ref().unwrap_or(&tsconfig.paths_dir);
    best.map(|(_, expanded)| {
        expanded
            .into_iter()
            .map(|(directory, target)| (anchor.join(directory), target))
            .collect()
    })
}

// Runner configs can be visible without being parsed as graph sources.
fn glob_project_root<'a>(inputs: &'a GraphEdgeBuildInputs<'_>, importer: &'a Path) -> &'a Path {
    importer
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(inputs.root) && *dir != inputs.root)
        .find(|dir| {
            ["vite.config", "vitest.config"].iter().any(|stem| {
                ["ts", "js", "mts", "mjs", "cts", "cjs"].iter().any(|ext| {
                    inputs
                        .graph_files
                        .contains_visible(&dir.join(format!("{stem}.{ext}")))
                })
            })
        })
        .unwrap_or(inputs.root)
}
