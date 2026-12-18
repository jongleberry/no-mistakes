//! Config files as they were at the merge base, read with one `cat-file` process.

use super::git::{git, redact_shas};
use anyhow::{bail, Context, Result};
use no_mistakes_invocation::RepoPath;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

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
/// With `explicit` (a path relative to `root`, from `check --config`) only that
/// file is read, because an explicit config loads alone with no discovery.
pub fn read_base_files(
    root: &Path,
    base_ref: &str,
    explicit: Option<&str>,
) -> Result<Vec<BaseFile>> {
    let merge_base = merge_base(root, base_ref)?;
    let toplevel = git(root, &["rev-parse", "--show-toplevel"])
        .with_context(|| format!("resolve Git toplevel for {base_ref}"))?;
    let toplevel = std::path::PathBuf::from(toplevel.trim())
        .canonicalize()
        .context("canonicalize Git toplevel")?;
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
    let listed = if explicit.is_some() {
        String::new()
    } else {
        git(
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
        .with_context(|| "list fragments at the merge base")?
    };
    let mut paths: Vec<String> = match explicit {
        Some(path) => vec![at(path)],
        None => CONFIG_EXTENSIONS
            .iter()
            .map(|extension| at(&format!(".no-mistakes.{extension}")))
            .collect(),
    };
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

/// Blob text for each path, `None` when the path is absent at `commit`.
fn cat_file(toplevel: &Path, commit: &str, paths: &[String]) -> Result<Vec<Option<String>>> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(toplevel)
        .args(["cat-file", "--batch"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("run git cat-file --batch")?;
    let mut input = String::new();
    for path in paths {
        input.push_str(&format!("{commit}:{path}\n"));
    }
    let mut stdin = child.stdin.take().context("open git cat-file stdin")?;
    // Git answers each request as it reads it, so write from a thread while this one
    // drains the output; writing it all first deadlocks once both pipes fill.
    let (written, output) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input.as_bytes()));
        let output = child.wait_with_output();
        (writer.join(), output)
    });
    let output = output.context("read git cat-file")?;
    if let Ok(Err(error)) = written {
        if output.status.success() {
            return Err(error).context("write to git cat-file");
        }
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "{}",
            redact_shas(&format!("git cat-file failed: {}", stderr.trim()))
        );
    }
    parse_batch(&output.stdout, paths.len())
}

pub(super) fn parse_batch(bytes: &[u8], count: usize) -> Result<Vec<Option<String>>> {
    let mut results = Vec::with_capacity(count);
    let mut at = 0;
    for _ in 0..count {
        let end = bytes[at..]
            .iter()
            .position(|byte| *byte == b'\n')
            .context("truncated git cat-file output")?;
        let header = String::from_utf8_lossy(&bytes[at..at + end]).into_owned();
        at += end + 1;
        if header.ends_with(" missing") {
            results.push(None);
            continue;
        }
        let size: usize = header
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse().ok())
            .with_context(|| format!("unexpected git cat-file header {header:?}"))?;
        if !header.contains(" blob ") || bytes.len() < at + size + 1 {
            bail!(
                "{}",
                redact_shas(&format!("cannot read {header:?} at the merge base"))
            );
        }
        results.push(Some(
            String::from_utf8_lossy(&bytes[at..at + size]).into_owned(),
        ));
        at += size + 1;
    }
    Ok(results)
}
