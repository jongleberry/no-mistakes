use crate::config_invalidation::checkout_endpoints;
use crate::diff_parser::{DiffFile, DiffFileStatus};
use anyhow::{bail, Result};
use no_mistakes_core::codebase::ts_source::SourceStore;
use std::path::{Path, PathBuf};

// Playwright restores each of these independently in BrowserContext.setStorageState.
const STATE_KEYS: [&str; 3] = ["cookies", "origins", "credentials"];

pub(super) fn may_have_changed<'a>(
    mut changes: impl Iterator<Item = &'a PathBuf>,
    deleted: &[PathBuf],
    patches: &[DiffFile],
    sources: &SourceStore,
) -> bool {
    // A deletion can refer to a file still present in the checkout. Check
    // patch evidence before consulting the current contents for the same reason.
    deleted.iter().any(|path| candidate(path))
        || patches.iter().any(|patch| {
            candidate(&patch.path) && patch_may_have_changed(patch, sources)
        })
        // A read or parse failure cannot rule out state. Keep the warning
        // and full-suite fallback for that candidate.
        || changes.any(|path| candidate(path) && possible_state(sources, path).unwrap_or(true))
}

fn patch_may_have_changed(patch: &DiffFile, sources: &SourceStore) -> bool {
    match patch_endpoints(patch, sources) {
        Ok((before, after)) => [&before, &after]
            .into_iter()
            .any(|source| possible_state_source(&patch.path, source).unwrap_or(true)),
        Err(_) => patch.removed_lines.iter().any(|line| removed_key(line)),
    }
}

fn patch_endpoints(patch: &DiffFile, sources: &SourceStore) -> Result<(String, String)> {
    if patch.status != DiffFileStatus::Modified {
        bail!("only a modified unified diff has two checkout sides")
    }
    let checkout = sources.read_path(&patch.path)?;
    let checkout = checkout.replace("\r\n", "\n");
    checkout_endpoints(&checkout, patch)
}

fn possible_state(sources: &SourceStore, path: &Path) -> Result<bool> {
    let source = sources.read_path(path)?;
    possible_state_source(path, &source)
}

fn possible_state_source(path: &Path, source: &str) -> Result<bool> {
    // State is a JSON object. Without an extension to say a file is JSON,
    // scripts, Dockerfiles and ignore files would otherwise count as broken state.
    if path.extension().is_none() && !source.trim_start().starts_with('{') {
        return Ok(false);
    }
    let value = serde_json::from_str::<serde_json::Value>(source)?;
    Ok(STATE_KEYS.iter().any(|key| value.get(*key).is_some()))
}

// A removed line may be only a fragment of a JSON member, so it cannot
// generally be parsed as a document. The colon may be on the next line.
fn removed_key(line: &str) -> bool {
    static MEMBERS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"("(?:[^"\\]|\\.)*")\s*(?::|$)"#).expect("valid JSON member pattern")
    });
    MEMBERS.captures_iter(line).any(|member| {
        serde_json::from_str::<String>(&member[1])
            .is_ok_and(|key| STATE_KEYS.contains(&key.as_str()))
    })
}

fn candidate(path: &Path) -> bool {
    let Some(extension) = path.extension() else {
        return true;
    };
    let name = path.file_name().and_then(|n| n.to_str());
    extension.eq_ignore_ascii_case("json")
        && !crate::prepared_plan::is_compiler_config_name(path)
        && !name.is_some_and(|n| {
            n == "package.json"
                || no_mistakes_core::codebase::lockfile::LOCKFILE_BASENAMES.contains(&n)
        })
}
