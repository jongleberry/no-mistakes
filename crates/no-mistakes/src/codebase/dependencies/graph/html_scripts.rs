//! Resolve module entrypoints relative to the bundled document, never its importer.
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::normalize_path;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub(super) fn targets(
    page: &Path,
    candidates: &[PathBuf],
    session: &AnalysisSession,
) -> Vec<PathBuf> {
    let source = match session.source_store_for_path(page).read_source_path(page) {
        Ok(source) => source,
        Err(error) => {
            session.record_check_source_failure(page, &error.to_string());
            return Vec::new();
        }
    };
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(&source));
    let tokenizer = Tokenizer::new(Scripts::default(), TokenizerOpts::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    let base = page.parent().unwrap_or(page);
    let mut paths = tokenizer
        .sink
        .0
        .take()
        .into_iter()
        .map(|src| normalize_path(&base.join(src)))
        .filter(|path| !super::exact_candidate(path, candidates).is_empty())
        .collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    paths
}

#[derive(Default)]
struct Scripts(RefCell<Vec<String>>);

fn attribute<'a>(tag: &'a Tag, name: &str) -> Option<&'a str> {
    tag.attrs
        .iter()
        .find(|attr| *attr.name.local == *name)
        .map(|attr| attr.value.trim())
}

impl TokenSink for Scripts {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let Token::TagToken(tag) = token else {
            return TokenSinkResult::Continue;
        };
        if tag.kind != TagKind::StartTag {
            return TokenSinkResult::Continue;
        }
        match &*tag.name {
            "script" => {
                if attribute(&tag, "type").is_some_and(|kind| kind.eq_ignore_ascii_case("module")) {
                    if let Some(src) = attribute(&tag, "src") {
                        if !src.starts_with(['/', '\\']) && !src.contains([':', '?', '#']) {
                            self.0.borrow_mut().push(src.to_owned());
                        }
                    }
                }
                TokenSinkResult::RawData(RawKind::ScriptData)
            }
            "style" => TokenSinkResult::RawData(RawKind::Rawtext),
            "title" | "textarea" => TokenSinkResult::RawData(RawKind::Rcdata),
            _ => TokenSinkResult::Continue,
        }
    }
}
