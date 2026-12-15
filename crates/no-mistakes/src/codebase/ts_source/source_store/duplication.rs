use super::{once_lock_slot, SourceStore};
use crate::codebase::rules::duplication::{collect_tree_sitter_tokens, DuplicationLanguage};
use dashmap::DashMap;
use no_mistakes_metrics::duplication::{collect_rust_tokens, SourceToken};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(crate) type DuplicationTokens = Result<Arc<[SourceToken]>, String>;
pub(super) type Slots = DashMap<(PathBuf, DuplicationLanguage), Arc<OnceLock<DuplicationTokens>>>;

impl SourceStore {
    pub(crate) fn duplication_tokens(
        &self,
        path: &Path,
        language: DuplicationLanguage,
    ) -> DuplicationTokens {
        let slot = once_lock_slot(
            self.duplication_tokens.get_or_init(DashMap::new),
            (path.to_path_buf(), language),
        );
        slot.get_or_init(|| {
            let source = self
                .read_source_path(path)
                .map_err(|error| format!("failed to read source: {error}"))?;
            let tokens = match language {
                DuplicationLanguage::Rust => collect_rust_tokens(&source)
                    .map_err(|_| "failed to parse Rust source".to_owned())?,
                DuplicationLanguage::JsTs => {
                    return Err("prepared tokens are unavailable".to_owned());
                }
                _ => collect_tree_sitter_tokens(language, &source)?,
            };
            Ok(Arc::from(tokens))
        })
        .clone()
    }
}
