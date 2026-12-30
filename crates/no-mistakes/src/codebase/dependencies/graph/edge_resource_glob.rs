fn glob_targets(
    candidates: &[PathBuf],
    cwd: &Path,
    pattern: &str,
    links: Option<&LinkedInputs>,
) -> Option<Vec<PathBuf>> {
    let matcher = GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
        .ok()?
        .compile_matcher();
    let absolute = Path::new(pattern).is_absolute();
    let aliases = links
        .filter(|inputs| !inputs.directory_links.is_empty())
        .map(|inputs| {
            LinkedPatterns::new(
                inputs,
                if absolute { inputs.root.as_path() } else { cwd },
                absolute,
                &[matcher.glob().regex().to_owned()],
            )
        })
        .transpose()
        .ok()?;
    let accepts = |candidate: &Path| {
        let path = if absolute {
            Some(candidate)
        } else {
            candidate.strip_prefix(cwd).ok()
        };
        path.is_some_and(|p| {
            matcher.is_match(no_mistakes_invocation::RepoPath::slash_portable_display(p))
        })
    };
    let mut found = Vec::new();
    let mut push = |slice: &[PathBuf]| found.extend(slice.iter().filter(|c| accepts(c)).cloned());
    if let (Some(paths), Some(inputs)) = (&aliases, links) {
        let key = ResourceResolutionKey::Glob {
            cwd: cwd.to_path_buf(),
            pattern: pattern.to_string(),
        };
        push(key_candidates(&key, candidates));
        for (target_dir, prefix) in paths.prefixes() {
            inputs.project_walk(prefix, false, |link| found.push(link.to_owned()));
            for candidate in paths_with_prefix(candidates, target_dir) {
                let Ok(rest) = candidate.strip_prefix(target_dir) else {
                    continue;
                };
                let alias = prefix.join(rest);
                if accepts(&alias) {
                    let (nodes, followed) = inputs.matched_projection(&alias, |node| {
                        !exact_candidate(node, candidates).is_empty()
                    });
                    found.extend(nodes);
                    found.extend(followed);
                }
            }
        }
        found.sort();
        found.dedup();
    } else {
        push(candidates);
    }
    Some(found)
}
