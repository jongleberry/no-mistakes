use super::languages::DuplicationLanguage;
use std::cell::RefCell;
use tree_sitter::{Parser, Tree};

/// Parses `source` with one parser per thread and language.
///
/// Building a `Parser` and loading a grammar for every file dominated the
/// Rust duplication pass. Each worker keeps the parser it already configured.
pub(super) fn parse_tree(language: DuplicationLanguage, source: &str) -> Result<Tree, String> {
    let grammar = language.tree_sitter_language().ok_or_else(|| {
        format!(
            "{} does not use a tree-sitter tokenizer",
            language.display_name()
        )
    })?;
    thread_local! {
        static PARSERS: RefCell<Vec<(DuplicationLanguage, Parser)>> = const { RefCell::new(Vec::new()) };
    }
    PARSERS.with(|cell| {
        let mut parsers = cell.borrow_mut();
        let index = if let Some(index) = parsers.iter().position(|(cached, _)| *cached == language)
        {
            index
        } else {
            let mut parser = Parser::new();
            parser.set_language(&grammar).map_err(|error| {
                format!(
                    "failed to load {} grammar: {error}",
                    language.display_name()
                )
            })?;
            parsers.push((language, parser));
            parsers.len() - 1
        };
        let conditional = (language == DuplicationLanguage::CSharp)
            .then(|| no_mistakes_csharp::analyze(source));
        let text = conditional
            .as_ref()
            .map(|conditional| conditional.source.as_ref())
            .unwrap_or(source);
        parsers[index]
            .1
            .parse(text, None)
            .ok_or_else(|| format!("failed to parse {} source", language.display_name()))
    })
}
