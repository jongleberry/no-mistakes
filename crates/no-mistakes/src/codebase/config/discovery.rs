use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::config::find_automatic_config_path;
use no_mistakes_config::v2::discover::legacy_guardrails;

pub(super) fn find_codebase_config_path(start: &Path) -> Result<Option<PathBuf>> {
    let mut current = start.to_path_buf();
    loop {
        if let Some(path) = find_automatic_config_path(&current, &[".no-mistakes"])? {
            return Ok(Some(path));
        }
        if !current.pop() {
            return Ok(None);
        }
    }
}

pub(super) fn reject_legacy_without_modern_config(start: &Path) -> Result<()> {
    if legacy_guardrails::automatic_legacy_path(start).is_none() {
        return Ok(());
    }
    let visible_paths = crate::codebase::ts_source::discover_visible_paths(start);
    legacy_guardrails::reject_automatic_when_no_modern_config(start, &visible_paths)
}
