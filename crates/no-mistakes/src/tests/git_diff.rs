//! Streams `git diff <base>...<head>` into the same unified-diff parser
//! `--diff-stdin` uses, so `--base`/`--head`/`--from-git-diff` planning gets
//! identical hunks, rename/delete facts, and selector/route/queue/HTTP
//! coverage hints instead of only file names (see
//! `changed_files::collect_changed_files`). On failure, classifies the
//! Git-input problem into a stable, greppable diagnostic code so a caller
//! never mistakes a broken revision range for "nothing changed."

use super::diff_parser::DiffFile;
use super::diff_parser::DiffStreamParser;
use crate::invocation::stream_command_lines;
use std::path::Path;
use std::process::Command;

/// A single diff line without a newline beyond this many bytes is rejected
/// as malformed rather than grown without bound.
const MAX_DIFF_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Stable, greppable diagnostic for a Git-input failure. `Display` embeds the
/// `[code]` token verbatim so it survives both the CLI's `eprintln!("error:
/// {error:#}")` and Node's `napi::Error::from_reason(format!("{error:#}"))` —
/// callers should match on the bracketed code, not the prose.
pub(crate) struct GitDiffError {
    code: &'static str,
    message: String,
}

impl GitDiffError {
    #[cfg(test)]
    pub(crate) fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Debug for GitDiffError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl std::fmt::Display for GitDiffError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} [{}]", self.message, self.code)
    }
}

impl std::error::Error for GitDiffError {}

pub(crate) fn stream_git_diff(
    root: &Path,
    base: &str,
    head: &str,
) -> anyhow::Result<Vec<DiffFile>> {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            // Force Git's C-quoted path grammar so tabs/newlines and
            // non-UTF-8 bytes never reach the line-oriented stream raw.
            // `DiffStreamParser` decodes valid UTF-8 paths and rejects
            // byte sequences that the public String API cannot represent.
            "core.quotePath=true",
            "diff",
            "--relative",
            "-M",
            "--unified=3",
            "--no-color",
            // A repo-local `diff.external`/`GIT_EXTERNAL_DIFF` or a
            // `.gitattributes` textconv driver can otherwise replace the
            // parseable unified-diff body with arbitrary output the parser
            // can't read, silently dropping real changed files.
            "--no-ext-diff",
            "--no-textconv",
            // Force git's own default prefixes so `diff.noprefix`/
            // `diff.mnemonicPrefix` config can't strip or rename them —
            // both the header split and the `---`/`+++` path stripping
            // below assume `a/`/`b/`.
            "--src-prefix=a/",
            "--dst-prefix=b/",
            &format!("{base}...{head}"),
        ])
        .current_dir(root);

    let mut parser = DiffStreamParser::new();
    let outcome = stream_command_lines(&mut command, MAX_DIFF_LINE_BYTES, &mut |line| {
        parser.push_line(line);
        Ok(())
    });

    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(io_error) if io_error.kind() == std::io::ErrorKind::InvalidData => {
            return Err(GitDiffError {
                code: "git-malformed-output",
                message: io_error.to_string(),
            }
            .into());
        }
        // Spawn failures and invocation-deadline timeouts are not Git-input
        // problems; propagate the raw `io::Error` unwrapped so existing
        // timeout detection (`invocation::timeout_exit_code`, which
        // downcasts to `std::io::Error` with kind `TimedOut`) still applies.
        Err(io_error) => return Err(io_error.into()),
    };

    if outcome.status.success() {
        return parser.finish_checked().map_err(|error| {
            GitDiffError {
                code: "git-malformed-output",
                message: format!("git diff returned a malformed path: {error}"),
            }
            .into()
        });
    }

    Err(classify_git_diff_failure(root, base, head, &outcome.stderr)?.into())
}

include!("git_diff/failure.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "git_diff/tests.rs"]
mod tests;
