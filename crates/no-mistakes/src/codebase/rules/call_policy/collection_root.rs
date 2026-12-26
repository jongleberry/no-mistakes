fn collection_root(
    input: &ExpandRequest<'_>,
    mut files: Vec<PathBuf>,
    empty_message: &str,
    exclude_roots: &GlobMatcher,
) -> Result<Option<CallRoot>> {
    if files.is_empty() {
        bail!("{}: {empty_message}", input.rule);
    }
    files.retain(|file| !excludes_root(input.root, file, exclude_roots));
    if files.is_empty() {
        return Ok(None);
    }
    for file in &files {
        reject_parse_error(input.rule, input.graph, input.root, file)?;
    }
    Ok(Some(CallRoot::Files { files }))
}
