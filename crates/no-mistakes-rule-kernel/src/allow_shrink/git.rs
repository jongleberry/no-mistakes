use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Read `config_file` from the merge base of `base_ref` and `HEAD`.
///
/// A missing revision, a missing merge base, or a blob that Git cannot show
/// is an error. Callers must fail the run instead of skipping the comparison.
pub fn read_config_at_merge_base(
    root: &Path,
    config_file: &Path,
    base_ref: &str,
) -> Result<String> {
    let base_ref = base_ref.trim();
    if base_ref.is_empty() {
        bail!("allow-list comparison base is missing");
    }
    if base_ref.starts_with('-') || base_ref.contains([' ', '\n', '\t']) {
        bail!("allow-list comparison base {base_ref:?} is not a Git revision");
    }
    let merge_base = git(root, &["merge-base", base_ref, "HEAD"])
        .with_context(|| format!("resolve merge base of {base_ref} and HEAD"))?;
    let toplevel = git(root, &["rev-parse", "--show-toplevel"])
        .with_context(|| format!("resolve Git toplevel for {base_ref}"))?;
    let toplevel = PathBuf::from(toplevel.trim())
        .canonicalize()
        .context("canonicalize Git toplevel")?;
    let config_file = absolute(root, config_file)?;
    let relative = config_file.strip_prefix(&toplevel).with_context(|| {
        format!(
            "config {} is outside the Git worktree {}",
            config_file.display(),
            toplevel.display()
        )
    })?;
    let relative = relative
        .to_str()
        .context("config path is not valid UTF-8")?
        .replace('\\', "/");
    if relative.is_empty() || relative.split('/').any(|part| part == "..") || relative.contains(':')
    {
        bail!("config path {relative:?} cannot be read from Git");
    }
    let spec = format!("{}:./{relative}", merge_base.trim());
    git(&toplevel, &["show", &spec]).with_context(|| format!("read {relative} at the merge base"))
}

fn absolute(root: &Path, path: &Path) -> Result<PathBuf> {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    joined.canonicalize().with_context(|| {
        format!(
            "read config {} for an allow-list comparison",
            joined.display()
        )
    })
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .with_context(|| format!("run git {}", args.join(" ")))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    bail!(
        "{}",
        redact_shas(&format!("git {} failed: {}", args.join(" "), stderr.trim()))
    );
}

fn redact_shas(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_hexdigit() {
            let start = index;
            while index < bytes.len() && bytes[index].is_ascii_hexdigit() {
                index += 1;
            }
            if index - start >= 7 {
                out.push_str("<sha>");
            } else {
                out.push_str(&text[start..index]);
            }
        } else {
            let ch = text[index..].chars().next().unwrap_or('\u{FFFD}');
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}
