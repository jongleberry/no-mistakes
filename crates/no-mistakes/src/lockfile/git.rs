fn find_git_root(dir: &Path) -> Result<Option<PathBuf>> {
    let mut command = std::process::Command::new("git");
    command
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(dir);
    let output = no_mistakes::invocation::command_output(&mut command)?;
    if output.status.success() {
        Ok(String::from_utf8(output.stdout)
            .ok()
            .map(|value| PathBuf::from(value.trim())))
    } else {
        Ok(None)
    }
}

enum RefContent {
    Skip,
    Readable(Option<String>),
}

fn git_content(git_root: &Path, git_ref: &str, rel: &str, kind: &str) -> Result<RefContent> {
    match lockfile::git_show_file(git_root, git_ref, rel) {
        Ok(Some(content)) => Ok(RefContent::Readable(Some(content))),
        Ok(None) if git_ref_exists(git_root, git_ref)? => Ok(RefContent::Readable(None)),
        Ok(None) => anyhow::bail!(
            "Could not retrieve `{rel}` at ref `{git_ref}`; ensure the {kind} ref exists in the git history"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            eprintln!("warning: {error}; skipping it");
            Ok(RefContent::Skip)
        }
        Err(error) => Err(error.into()),
    }
}
