use super::{suppression::DirectiveRanges, CheckFactMap, DuplicationLanguage, SourceStore};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_metrics::duplication::SourceToken;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

type Tokens = Result<Arc<[SourceToken]>, String>;

/// OXC facts belong to the caller's single parse. Python and tree-sitter projections
/// belong only to this group of duplication applications.
pub(super) struct Pass<'a> {
    facts: Option<&'a CheckFactMap>,
    slots: dashmap::DashMap<PathBuf, Arc<OnceLock<Tokens>>>,
}

impl<'a> Pass<'a> {
    pub(super) fn new(facts: Option<&'a CheckFactMap>) -> Self {
        Self {
            facts,
            slots: dashmap::DashMap::new(),
        }
    }

    pub(super) fn tokens(
        &self,
        sources: &SourceStore,
        path: &Path,
        language: DuplicationLanguage,
        source: &str,
    ) -> Tokens {
        // Each normalized path has one language. Release the map guard before parsing.
        let slot = Arc::clone(self.slots.entry(path.to_owned()).or_default().value());
        slot.get_or_init(|| {
            if language == DuplicationLanguage::Python {
                let module = sources.python_module(path, source)?;
                return Ok(super::python_tokens::collect(&module, source).into());
            }
            super::collect_tree_sitter_tokens(language, source).map(Arc::from)
        })
        .clone()
    }
}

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
    Generated,
    Skipped,
}

pub(super) fn prepare_file<'a>(
    root: &Path,
    path: &Path,
    pass: &Pass<'a>,
    sources: &SourceStore,
    include_generated: bool,
) -> PreparedFile<'a> {
    let Some(language) = DuplicationLanguage::from_path(path) else {
        return PreparedFile::Skipped;
    };
    let source = match sources.read_source_path(path) {
        Ok(source) => source,
        Err(error) => {
            return PreparedFile::Unanalyzable(
                path.to_owned(),
                format!("failed to read source: {error}"),
            );
        }
    };
    if !include_generated && super::generated::generated(language, &source) {
        return PreparedFile::Generated;
    }
    let suppressed = DirectiveRanges::for_file(sources, path);
    let tokens = match language {
        DuplicationLanguage::JsTs => match pass
            .facts
            .and_then(|facts| facts.ts.get(path))
            .and_then(|facts| facts.complexity.duplication.as_deref())
        {
            Some(tokens) => Ok(TokenSlice::Borrowed(tokens)),
            None => Err("prepared tokens are unavailable".to_owned()),
        },
        _ => pass
            .tokens(sources, path, language, &source)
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
