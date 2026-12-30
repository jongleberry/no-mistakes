struct FileGlobOutputs {
    path: PathBuf,
    edges: Vec<Edge>,
    unresolved: Vec<(String, u32)>,
    glob_targets: Vec<GlobImportTarget>,
    unresolved_globs: Vec<no_mistakes_ts_facts::extract::ComputedGlob>,
}

fn collect_file_glob_outputs(
    inputs: &GraphEdgeBuildInputs<'_>,
    glob_inputs: &GlobMatchInputs<'_>,
    path: &Path,
    facts: &TsFileFacts,
) -> FileGlobOutputs {
    let mut edges = Vec::new();
    let mut unresolved = Vec::new();
    let mut seen_unresolved = crate::fx::fx_set();
    let mut glob_targets = Vec::new();
    let mut unresolved_globs = Vec::new();
    for glob in &facts.namespaces.import_meta_globs {
        for (input, line) in unresolved_alias_inputs(glob_inputs, path, glob) {
            if seen_unresolved.insert((line, input.clone())) {
                unresolved.push((input, line));
            }
        }
        let import_name = glob.import_name.as_deref().filter(|name| *name != "*");
        if !glob.asset_query {
            if let Some(unread_glob) = unresolved_code_glob(glob_inputs, path, glob) {
                unresolved_globs.push(unread_glob);
            }
        }
        let Some(rules) = glob_rules(glob_inputs, path, &glob.patterns, glob.base.as_deref())
        else {
            continue;
        };
        let kind = if glob.eager {
            EdgeKind::Import
        } else {
            EdgeKind::ConditionalDynamicImport
        };
        let (targets, linked_failed) =
            glob_matched_targets(inputs.graph_files, &rules, glob.exhaustive, path, |link| {
                edges.push((
                    NodeId::file_in(&inputs.interner, path),
                    NodeId::file_in(&inputs.interner, link),
                    kind,
                ));
            });
        if linked_failed
            && !glob.asset_query
            && !unresolved_globs.iter().any(|g| g.line == glob.line)
        {
            unresolved_globs.push(failed_linked_glob(glob, import_name));
        }
        for target in targets {
            edges.push((
                NodeId::file_in(&inputs.interner, path),
                NodeId::file_in(&inputs.interner, &target),
                kind,
            ));
            glob_targets.push(GlobImportTarget {
                target,
                import_name: import_name.map(str::to_owned),
                asset_query: glob.asset_query,
            });
        }
    }
    FileGlobOutputs {
        path: path.to_path_buf(),
        edges,
        unresolved,
        glob_targets,
        unresolved_globs,
    }
}

fn glob_matched_targets(
    files: &GraphFiles,
    rules: &[GlobRule],
    exhaustive: bool,
    importer: &Path,
    followed: impl FnMut(&Path),
) -> (Vec<PathBuf>, bool) {
    let mut matched: Vec<PathBuf> = glob_candidates(files, rules)
        .filter(|target| *target != importer && glob_includes(rules, target, exhaustive))
        .cloned()
        .collect();
    let linked_failed = files
        .linked_inputs
        .as_deref()
        .filter(|inputs| !inputs.directory_links.is_empty())
        .is_some_and(|links| {
            linked_glob_targets(files, links, rules, exhaustive, importer, &mut matched, followed)
        });
    (matched, linked_failed)
}

fn linked_glob_targets(
    files: &GraphFiles,
    links: &LinkedInputs,
    rules: &[GlobRule],
    exhaustive: bool,
    importer: &Path,
    matched: &mut Vec<PathBuf>,
    mut followed: impl FnMut(&Path),
) -> bool {
    let expressions: Vec<String> = rules
        .iter()
        .map(|rule| {
            let raw = rule.matcher.full.glob().regex();
            let body = raw
                .strip_prefix("(?-u)^")
                .or_else(|| raw.strip_prefix('^'))
                .unwrap_or(raw);
            let body = body.strip_suffix('$').unwrap_or(body);
            let base = no_mistakes_invocation::RepoPath::slash_portable_display(&rule.base);
            format!("(?-u)^{}/{body}$", regex::escape(&base))
        })
        .collect();
    let Ok(patterns) = LinkedPatterns::with_positive(links, &links.root, true, &expressions, |i| !rules[i].negative) else {
        return true;
    };
    let mut seen = std::collections::BTreeSet::new();
    for (target_dir, prefix) in patterns.prefixes() {
        let mut positive_match = false;
        for candidate in paths_with_prefix(files.all(), target_dir) {
            if !files.contains_visible(candidate) {
                continue;
            }
            let Ok(rest) = candidate.strip_prefix(target_dir) else {
                continue;
            };
            let alias = prefix.join(rest);
            positive_match |= rules.iter().any(|rule| !rule.negative && rule.matches(&alias, exhaustive));
            if glob_includes(rules, &alias, exhaustive) {
                let (nodes, dirs) = links.matched_projection(&alias, |node| {
                    node != importer && files.contains_visible(node)
                });
                matched.extend(nodes);
                seen.extend(dirs);
            }
        }
        // An empty scan still reads the link. Honor explicit exclusions when
        // all positive matches were filtered out.
        if !positive_match {
            links.project_walk(prefix, false, |link| { seen.insert(link.to_owned()); });
        }
    }
    for dir in seen {
        followed(&dir);
    }
    matched.sort();
    matched.dedup();
    false
}

/// A positive rule can match only below its base. Normalized graph paths
/// are byte-sorted, so a shared base bounds the scan. Keep component and
/// exclusion checks in glob_includes, including for same-prefix siblings.
fn glob_candidates<'a>(
    files: &'a GraphFiles,
    rules: &[GlobRule],
) -> impl Iterator<Item = &'a PathBuf> {
    let mut bases = rules
        .iter()
        .filter(|rule| !rule.negative)
        .map(|rule| rule.base.as_path());
    let range = match bases.next() {
        None => 0..0,
        Some(base)
            if !no_mistakes_invocation::platform::path::is_windows_host()
                && bases.all(|other| other == base) =>
        {
            let candidates = paths_with_prefix(files.all(), base);
            let start = files
                .all
                .partition_point(|path| path.as_os_str() < base.as_os_str());
            start..start + candidates.len()
        }
        // Windows paths can use either separator for the same component.
        Some(_) => 0..files.all.len(),
    };
    files.all[range.clone()]
        .iter()
        .zip(&files.visible[range])
        .filter_map(|(path, flag)| (*flag == 1).then_some(path))
}

#[cfg(test)]
#[path = "edge_import_meta_glob_targets_tests.rs"]
mod edge_import_meta_glob_targets_tests;
