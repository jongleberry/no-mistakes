//! Recognize procedural-only chunks inside an already identified PL/pgSQL body.
use sqlparser::ast::Statement::{self, Commit, StartTransaction};
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::borrow::Cow;
mod assignment;
pub(super) use assignment::{comma_parts as assignment_parts, target as assignment_target};
mod blocks;
mod certification;
pub(super) use certification::recover_do_body;
mod commands;
mod conditions;
mod declaration;
mod filter;
pub(super) use filter::filter_body;
mod keywords;
mod labels;
mod lock_values;
pub(crate) fn procedural_values(sql: &str, declarations: bool) -> Vec<sqlparser::ast::Expr> {
    let tokens = super::super::super::unicode::tokenize_escape_continuations(sql, false);
    let mut state = BodyState {
        declarations,
        ..Default::default()
    };
    super::super::chunks::located_chunks(&tokens)
        .flat_map(|chunk| lock_values::lock_values(chunk, &mut state))
        .collect()
}
mod raise;
pub(super) use raise::invalid_standalone_raise;
mod ranges;
mod sql;
mod wrapper;
pub(super) use wrapper::complete as complete_wrapper;

const MAX_CONTROL_DEPTH: u8 = 64;

/// Declaration sections last across semicolon chunks, including in nested blocks.
#[derive(Default)]
pub(crate) struct BodyState {
    pub(crate) declarations: bool,
    do_body: bool,
    pending_label: Option<String>,
    blocks: Vec<wrapper::Block>,
    control_depth: u8,
    unprojected_sql: bool,
}

impl BodyState {
    pub(crate) fn control_chunk(&mut self, tokens: &[TokenWithSpan]) -> bool {
        self.unprojected_sql = false;
        let normalized = ranges::normalize(tokens);
        let Some(code) = ranges::code_tokens(&normalized) else {
            return false;
        };
        let refs: Vec<_> = code.iter().map(Cow::as_ref).collect();
        self.control(&refs)
    }

    fn control_inner(&mut self, code: &[&Token]) -> bool {
        let (opening, code) = labels::split(code);
        let Some(first) = code.first() else {
            return false;
        };
        if word(first, "DECLARE") {
            if self.declarations && opening.is_some() {
                return false;
            }
            let Some(label) = wrapper::merge_label(self.pending_label.take(), opening) else {
                return false;
            };
            self.pending_label = label;
            self.declarations = true;
            let tail = wrapper::after_declares(&code[1..]);
            return if tail.first().is_some_and(|token| word(token, "BEGIN")) {
                self.control(tail)
            } else {
                tail.is_empty() || declaration::matches(tail)
            };
        }
        if word(first, "BEGIN") {
            let invalid_declare_label = self.declarations && opening.is_some();
            self.declarations = false;
            if invalid_declare_label || wrapper::transaction_begin(&code[1..]) {
                return false;
            }
            let Some(block_label) = wrapper::merge_label(self.pending_label.take(), opening) else {
                return false;
            };
            self.blocks.push(wrapper::Block::Begin(block_label, false));
            return code.len() == 1 || self.control(&code[1..]);
        }
        if word(first, "END") {
            return !self.declarations && self.close_block(&code[1..]);
        }
        if self.declarations {
            return opening.is_none() && declaration::matches(code);
        }
        if matches!(code, [Token::ShiftLeft, Token::Word(_), Token::ShiftRight, next, ..] if word(next, "IF"))
        {
            self.control(&code[3..]);
            return false;
        }
        if let Some(matched) = self.control_branch(first, code, opening) {
            return matched;
        }
        if word(first, "NULL") {
            return code.len() == 1;
        }
        // RETURN QUERY carries SQL. If that SQL is unknown, keep its marker.
        if word(first, "RETURN") && code.get(1).is_some_and(|next| word(next, "QUERY")) {
            return false;
        }
        if word(first, "PERFORM") {
            return sql::perform(&code[1..]);
        }
        if let Some(value) =
            assignment::target_end(code).and_then(|at| assignment::value(&code[at + 1..]))
        {
            self.unprojected_sql |= super::super::source::has_relation(&value);
            return true;
        }
        if let Some(valid) = keywords::keyword_statement(&self.blocks, first, code, self.do_body) {
            return valid;
        }
        if sql::dynamic_format(code) {
            self.unprojected_sql = true;
            return true;
        }
        commands::matches(code) || sql::matches(code)
    }
}

fn label(token: &Token) -> bool {
    matches!(token, Token::Word(word) if crate::source::plpgsql_label_word(word))
}
fn boundary(code: &[&Token], expected: &str) -> Option<usize> {
    crate::parse::procedural_boundary::find(code.iter().copied().enumerate().skip(1), expected)
}

fn word(token: &Token, expected: &str) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

fn is_begin_or_end(s: &Statement) -> bool {
    matches!(
        s,
        StartTransaction { begin: true, .. } | Commit { end: true, .. }
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
