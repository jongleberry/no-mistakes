fn collect_test_edges(
    root: &Path,
    files: &[PathBuf],
    test_filter: Option<&crate::codebase::testing_analysis::test_filter::TestFileFilter>,
    interner: &PathInterner,
) -> Vec<Edge> {
    let file_set: HashSet<&PathBuf> = files.iter().collect();

    let test_exts = ["mts", "ts", "tsx", "mjs", "js", "jsx"];
    let test_variants = ["test", "spec"];

    files
        .par_iter()
        .filter(|path| test_filter.is_none_or(|filter| filter.is_match(root, path)))
        .flat_map_iter(|path| {
            let mut edges = Vec::new();
            let stem = match path.file_stem().and_then(|s| s.to_str()) {
                Some(s) => s.to_string(),
                None => return edges,
            };
            let dir = path.parent().unwrap_or(Path::new(""));

            let source_stem = test_variants.iter().find_map(|&v| {
                let suffix = format!(".{v}");
                stem.strip_suffix(&suffix).map(str::to_string)
            });

            if let Some(src_stem) = source_stem {
                for ext in &test_exts {
                    let src_path = dir.join(format!("{src_stem}.{ext}"));
                    if file_set.contains(&src_path) {
                        edges.push((
                            NodeId::file_in(interner, path.as_path()),
                            NodeId::file_in(interner, src_path),
                            EdgeKind::TestOf,
                        ));
                    }
                }
            }
            edges
        })
        .collect()
}

fn is_markdown_page(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("md" | "mdx")
    )
}

/// The Markdown pages among `files` whose links are missing from the graph,
/// each with the reason. The store remembers a failed read, so asking after
/// the graph build reads nothing again.
pub fn unread_markdown_pages<'a>(
    files: impl IntoIterator<Item = &'a Path>,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<(PathBuf, String)> {
    let pages: std::collections::BTreeSet<&Path> = files
        .into_iter()
        .filter(|path| is_markdown_page(path))
        .collect();
    pages
        .into_par_iter()
        .filter_map(|path| {
            let error =
                crate::codebase::ts_source::SourceStore::read_any_encoding(Some(sources), path)
                    .err()?;
            // Every other encoding is decoded, so invalid data is broken UTF-16.
            let cause = if error.kind() == std::io::ErrorKind::InvalidData {
                "it starts as UTF-16 but is not valid UTF-16".to_string()
            } else {
                error.to_string()
            };
            Some((
                path.to_path_buf(),
                format!("cannot read this Markdown page, so its links are missing: {cause}"),
            ))
        })
        .collect()
}

/// Collect `MarkdownLink` edges from `.md` files to the files they link to.
fn collect_md_edges(
    all_files: &[PathBuf],
    graph_files: &GraphFiles,
    interner: &PathInterner,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Vec<Edge> {
    let md_files: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| is_markdown_page(path))
        .cloned()
        .collect();

    md_files
        .into_par_iter()
        .flat_map_iter(|path| {
            // `unread_markdown_pages` names the page to dependency queries and test plans; `flow` does not.
            // ast-grep-ignore: no-discarded-source-read
            let Ok(source) =
                crate::codebase::ts_source::SourceStore::read_any_encoding(sources, &path)
            else {
                return vec![];
            };
            let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
            crate::codebase::md_links::extract_links(&source)
                .into_iter()
                .flat_map(|link| {
                    if crate::codebase::md_links::is_external(&link) {
                        return Vec::new();
                    }
                    let clean = link
                        .split('?')
                        .next()
                        .unwrap_or(&link)
                        .split('#')
                        .next()
                        .unwrap_or(&link);
                    let target = no_mistakes_invocation::RepoPath::resolve_os_path(&dir, clean);
                    // Resolve `..` lexically (no filesystem access) so the path
                    // matches the normalized form used elsewhere in the graph.
                    let target = crate::codebase::ts_resolver::normalize_path(&target);
                    // Canonical remapping belongs in `visible_paths`, not exact
                    // membership. Markdown targets may be the real path while
                    // discovery recorded a symlink spelling.
                    graph_files
                        .visible_paths(&target)
                        .into_iter()
                        .map(|visible| {
                            (
                                NodeId::file_in(interner, path.as_path()),
                                NodeId::file_in(interner, visible),
                                EdgeKind::MarkdownLink,
                            )
                        })
                        .collect()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
