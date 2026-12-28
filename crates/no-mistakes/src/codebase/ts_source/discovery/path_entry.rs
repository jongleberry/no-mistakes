/// The `skipDirectories` entries that `complexity` and `unique-exports` apply
/// on top of the shared file view, which only compares plain names: a
/// repository-relative path such as `web/gen`, and a name written with a
/// trailing slash such as `gen/`, which means the same as `gen`.
///
/// Built once per rule application.
pub(crate) struct RuleSkipEntries<'a> {
    repo_root: &'a Path,
    paths: Option<PathEntries<'a>>,
    slashed: Option<(SkipDirMatcher, std::collections::HashSet<&'a str>)>,
    scope_roots: Vec<PathBuf>,
}

/// A rule that names the folder keeps it: an `include` always decides for
/// itself (it may name the folder through braces or wildcards, which cannot be
/// judged here), and so does a target root at or below the folder.
struct PathEntries<'a> {
    matcher: SkipDirMatcher,
    targets: Vec<(&'a Path, SkipDirMatcher)>,
}

impl<'a> RuleSkipEntries<'a> {
    pub(crate) fn new(
        repo_root: &'a Path,
        include: &[String],
        targets: &'a [PathBuf],
        skip: &'a [String],
        files: &[PathBuf],
    ) -> Self {
        let (paths, names): (Vec<&str>, Vec<&str>) = skip
            .iter()
            .map(String::as_str)
            .partition(|entry| entry.trim_end_matches('/').contains('/'));
        let slashed: std::collections::HashSet<&str> = names
            .iter()
            .filter(|entry| entry.ends_with('/'))
            .map(|entry| entry.trim_end_matches('/'))
            .collect();
        let slashed = (!slashed.is_empty())
            .then(|| (SkipDirMatcher::from_iter(slashed.iter().copied()), slashed));
        let scope_roots = if slashed.is_some() {
            roots_with_own_include(repo_root, targets, include, skip, files)
        } else {
            Vec::new()
        };
        let paths = (include.is_empty() && !paths.is_empty()).then(|| {
            let matcher = SkipDirMatcher::from_iter(paths.iter().copied());
            let targets = targets
                .iter()
                .filter_map(|target| {
                    let relative = target.strip_prefix(repo_root).ok()?;
                    let relative =
                        no_mistakes_invocation::RepoPath::from_relative_os_path(relative).ok()?;
                    Some((target.as_path(), matcher.rebased_for(&relative)))
                })
                .collect();
            PathEntries { matcher, targets }
        });
        Self {
            repo_root,
            paths,
            slashed,
            scope_roots,
        }
    }

    pub(crate) fn skips(&self, path: &Path) -> bool {
        let by_path = self.paths.as_ref().is_some_and(|entries| {
            let kept = entries.targets.iter().any(|(target, rebased)| {
                path.starts_with(target) && !rebased.matches(target, path, false)
            });
            !kept && entries.matcher.matches(self.repo_root, path, false)
        });
        by_path || self.skips_by_slashed_name(path)
    }

    fn skips_by_slashed_name(&self, path: &Path) -> bool {
        self.slashed.as_ref().is_some_and(|(matcher, names)| {
            matcher.matches(self.repo_root, path, false)
                && !crate::codebase::rules::file_allowed_by_roots_and_skip(
                    self.repo_root,
                    names,
                    path,
                    &self.scope_roots,
                )
        })
    }
}

/// `project_roots` plus the folders `include` names, under the repository root
/// and under each project root.
#[doc(hidden)]
pub fn roots_with_own_include(
    root: &Path,
    project_roots: &[PathBuf],
    include: &[String],
    skip: &[String],
    files: &[PathBuf],
) -> Vec<PathBuf> {
    // `gen/` names the folder `gen`, also where an `include` reopens it.
    let skip: Vec<String> = skip
        .iter()
        .map(|entry| entry.trim_end_matches('/').to_string())
        .collect();
    let mut roots = project_roots.to_vec();
    for base in std::iter::once(root).chain(project_roots.iter().map(PathBuf::as_path)) {
        for include in include {
            crate::check_discovery::preserved_roots::push_include_preserved_roots_from_files(
                &mut roots, base, include, &skip, files,
            );
        }
    }
    roots
}
