//! Config files as they were at the merge base, read with one `cat-file` process.

use super::batch::cat_file;
use super::git::git;
use anyhow::{bail, Context, Result};
use no_mistakes_invocation::RepoPath;
use std::path::Path;

/// Extensions a config file or fragment may have; mirrors `CONFIG_EXTENSIONS`
/// in the `no-mistakes` crate, which a test there keeps in step.
pub const CONFIG_EXTENSIONS: &[&str] = &["yaml", "yml", "json", "jsonc"];

/// One file at the merge base. `path` is relative to the check root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseFile {
    pub path: String,
    pub source: String,
}

/// The root config candidates and every `.no-mistakes/rules/**` fragment at
/// the merge base of `base_ref` and `HEAD`.
///
/// A file that does not exist at the base is simply absent. A bad revision, a
/// missing merge base, or a blob Git cannot show is an error: the caller must
/// fail the run instead of skipping the comparison.
///
/// With `explicit` (the file `check --config` selected, which may sit above
/// `root`) only that file is read, because an explicit config loads alone with
/// no discovery. Its `path` is relative to the Git toplevel; the caller renames it.
pub fn read_base_files(
    root: &Path,
    base_ref: &str,
    explicit: Option<&Path>,
) -> Result<Vec<BaseFile>> {
    let merge_base = merge_base(root, base_ref)?;
    let toplevel = git(root, &["rev-parse", "--show-toplevel"])
        .with_context(|| format!("resolve Git toplevel for {base_ref}"))?;
    let toplevel = std::path::PathBuf::from(toplevel.trim())
        .canonicalize()
        .context("canonicalize Git toplevel")?;
    crate::git_partial_clone::warn_if_partial_clone(&toplevel)?;
    if let Some(path) = explicit {
        let target = path
            .canonicalize()
            .context("canonicalize the config path")?;
        // Validate today's target, but let Git follow the link in the base tree.
        RepoPath::from_os_path(&toplevel, &target)
            .with_context(|| format!("{} is outside the Git worktree", target.display()))?;
        let absolute = std::path::absolute(path)?;
        let path = absolute
            .parent()
            .context("config parent")?
            .canonicalize()?
            .join(absolute.file_name().context("config filename")?);
        let name = RepoPath::from_os_path(&toplevel, &path)
            .with_context(|| format!("{} is outside the Git worktree", path.display()))?;
        let name = name.as_str().to_string();
        let source = cat_file(&toplevel, &merge_base, std::slice::from_ref(&name))?.pop();
        return Ok(source
            .flatten()
            .map(|source| BaseFile { path: name, source })
            .into_iter()
            .collect());
    }
    let root = root.canonicalize().context("canonicalize the check root")?;
    let prefix = RepoPath::from_os_path(&toplevel, &root)
        .with_context(|| format!("{} is outside the Git worktree", root.display()))?;
    let prefix = prefix.as_str().trim_end_matches('/').to_string();
    let at = |name: &str| {
        if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        }
    };
    let listed = git(
        &toplevel,
        &[
            "ls-tree",
            "-r",
            "--name-only",
            "-z",
            &merge_base,
            "--",
            &at(".no-mistakes/rules"),
        ],
    )
    .with_context(|| "list fragments at the merge base")?;
    let mut paths: Vec<String> = CONFIG_EXTENSIONS
        .iter()
        .map(|extension| at(&format!(".no-mistakes.{extension}")))
        .collect();
    paths.extend(
        listed
            .split('\0')
            .filter(|path| is_fragment(path))
            .map(str::to_string),
    );
    let sources = cat_file(&toplevel, &merge_base, &paths)?;
    let strip = if prefix.is_empty() {
        0
    } else {
        prefix.len() + 1
    };
    Ok(paths
        .iter()
        .zip(sources)
        .filter_map(|(path, source)| {
            source.map(|source| BaseFile {
                path: path[strip..].to_string(),
                source,
            })
        })
        .collect())
}

/// Fail fast when `base_ref` has no merge base with `HEAD`, without reading files.
pub fn probe_merge_base(root: &Path, base_ref: &str) -> Result<()> {
    merge_base(root, base_ref).map(drop)
}

fn merge_base(root: &Path, base_ref: &str) -> Result<String> {
    let base_ref = base_ref.trim();
    if base_ref.is_empty() {
        bail!("allow-list comparison base is missing");
    }
    if base_ref.starts_with('-') || base_ref.contains([' ', '\n', '\t']) {
        bail!("allow-list comparison base {base_ref:?} is not a Git revision");
    }
    let merge_base = git(root, &["merge-base", base_ref, "HEAD"])
        .with_context(|| format!("resolve merge base of {base_ref} and HEAD"))?;
    Ok(merge_base.trim().to_string())
}

pub(super) fn is_fragment(path: &str) -> bool {
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    !name.starts_with('.') && CONFIG_EXTENSIONS.contains(&extension)
}
