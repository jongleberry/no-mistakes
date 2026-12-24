//! The parts of a migration file that a migration tool runs only to undo the migration.
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::ops::Range;

/// The lines after each comment that starts a rollback, up to the one that starts the forward
/// part again. Comments of other tools are not known here.
pub fn rollback_sections(tokens: &[TokenWithSpan]) -> Vec<Range<usize>> {
    let mut sections = Vec::new();
    let mut start = None;
    for token in tokens {
        let Token::Whitespace(Whitespace::SingleLineComment { comment, .. }) = &token.token else {
            continue;
        };
        let line = token.span.start.line as usize;
        match starts_rollback(comment) {
            Some(true) => start = start.or(Some(line)),
            Some(false) => sections.extend(start.take().map(|start| start..line)),
            None => {}
        }
    }
    sections.extend(start.map(|start| start..usize::MAX));
    sections
}

fn starts_rollback(comment: &str) -> Option<bool> {
    let comment = comment.to_ascii_lowercase();
    let words: Vec<_> = comment.split_whitespace().collect();
    match words[..] {
        // dbmate, goose, sql-migrate and node-pg-migrate.
        ["migrate:down", ..] | ["+goose" | "+migrate", "down", ..] | ["down", "migration"] => {
            Some(true)
        }
        ["migrate:up", ..] | ["+goose" | "+migrate", "up", ..] | ["up", "migration"] => Some(false),
        _ => None,
    }
}
