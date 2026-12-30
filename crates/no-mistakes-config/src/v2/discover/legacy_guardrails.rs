use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

/// Error marker for a legacy `.guardrailsrc` rejection.
#[derive(Debug, Clone)]
pub struct LegacyGuardrailsConfigError {
    path: PathBuf,
}

impl std::fmt::Display for LegacyGuardrailsConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "legacy config file {} is no longer read; move its settings to .no-mistakes.yml",
            self.path.display()
        )
    }
}

impl std::error::Error for LegacyGuardrailsConfigError {}

pub fn is_legacy_guardrails_error(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<LegacyGuardrailsConfigError>()
            .is_some()
    })
}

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
    Err(LegacyGuardrailsConfigError {
        path: path.to_path_buf(),
    }
    .into())
}
