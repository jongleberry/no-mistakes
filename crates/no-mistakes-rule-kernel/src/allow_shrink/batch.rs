//! `git cat-file --batch`: many blobs from one process.

use super::git::redact_shas;
use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Blob text for each path, `None` when the path is absent at `commit`.
pub(super) fn cat_file(
    toplevel: &Path,
    commit: &str,
    paths: &[String],
) -> Result<Vec<Option<String>>> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(toplevel)
        .args(["cat-file", "--batch", "--follow-symlinks"])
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
