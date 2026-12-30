use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

pub fn reject_explicit(path: &Path) -> Result<()> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let stem = path.file_stem().and_then(|stem| stem.to_str());
    if crate::CONFIG_EXTENSIONS.contains(&extension.unwrap_or(""))
        && matches!(stem, Some(".guardrailsrc" | "guardrailsrc"))
    {
        reject(path)?;
    }
    Ok(())
}

pub fn reject_automatic(root: &Path) -> Result<()> {
    for extension in crate::CONFIG_EXTENSIONS {
        let path = RepoPath::resolve_os_path(root, &format!(".guardrailsrc.{extension}"));
        if path.exists() {
            reject(&path)?;
        }
    }
    Ok(())
}

fn reject(path: &Path) -> Result<()> {
    anyhow::bail!(
        "legacy config file {} is no longer read; move its settings to .no-mistakes.yml",
        path.display()
    )
}
