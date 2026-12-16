use super::{suppression::DirectiveRanges, CheckFactMap, DuplicationLanguage, SourceStore};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_metrics::duplication::SourceToken;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) enum TokenSlice<'a> {
    Borrowed(&'a [SourceToken]),
    Owned(Arc<[SourceToken]>),
}

impl TokenSlice<'_> {
    pub(super) fn as_slice(&self) -> &[SourceToken] {
        match self {
            Self::Borrowed(tokens) => tokens,
            Self::Owned(tokens) => tokens,
        }
    }
}

pub(super) struct Input<'a> {
    pub(super) file: String,
    pub(super) tokens: TokenSlice<'a>,
    pub(super) suppressed: DirectiveRanges,
}

pub(super) enum PreparedFile<'a> {
    Ready(DuplicationLanguage, Input<'a>),
    Unanalyzable(PathBuf, String),
    Skipped,
}

pub(super) fn prepare_file<'a>(
    root: &Path,
    path: &Path,
    facts: Option<&'a CheckFactMap>,
    sources: &SourceStore,
) -> PreparedFile<'a> {
    let Some(language) = DuplicationLanguage::from_path(path) else {
        return PreparedFile::Skipped;
    };
    let suppressed = sources
        .read_source_path(path)
        .map(|source| DirectiveRanges::from_source_for_path(&source, path))
        .unwrap_or_default();
    let tokens = match language {
        DuplicationLanguage::JsTs => match facts
            .and_then(|facts| facts.ts.get(path))
            .and_then(|facts| facts.complexity.duplication.as_deref())
        {
            Some(tokens) => Ok(TokenSlice::Borrowed(tokens)),
            None => Err("prepared tokens are unavailable".to_owned()),
        },
        _ => sources
            .duplication_tokens(path, language)
            .map(TokenSlice::Owned),
    };
    match tokens {
        Ok(tokens) => PreparedFile::Ready(
            language,
            Input {
                file: relative_slash_path(root, path),
                tokens,
                suppressed,
            },
        ),
        Err(reason) => {
            if suppressed.covers_file() {
                PreparedFile::Skipped
            } else {
                PreparedFile::Unanalyzable(path.to_path_buf(), reason)
            }
        }
    }
}
