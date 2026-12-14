use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::BTreeMap;

pub(super) fn do_body<'a>(tokens: &[&'a TokenWithSpan], at: usize) -> Option<(&'a str, usize)> {
    let prev = at.checked_sub(1).and_then(|i| tokens.get(i)).copied();
    if prev.is_some_and(|t| word(t, "LANGUAGE")) {
        return None;
    }
    match &tokens[at].token {
        Token::DollarQuotedString(body) => {
            let prefix_len = body.tag.as_ref().map_or(2, |tag| tag.chars().count() + 2);
            Some((&body.value, prefix_len))
        }
        Token::SingleQuotedString(value) => Some((value.as_str(), 1)),
        _ => None,
    }
}

pub(super) fn start_line(code: &[&TokenWithSpan]) -> usize {
    code.first()
        .map_or(1, |token| token.span.start.line as usize)
}

pub(super) fn start_column(code: &[&TokenWithSpan]) -> usize {
    code.first()
        .map_or(0, |token| token.span.start.column as usize)
}

pub(super) fn body_position(
    outer: &TokenWithSpan,
    prefix_len: usize,
    code: &[&TokenWithSpan],
) -> (usize, usize) {
    body_offset(outer, prefix_len, code.first().copied())
}

pub(super) struct BodySpan {
    pub(super) start: (usize, usize),
    pub(super) end: (usize, usize),
    pub(super) order: Vec<usize>,
}

#[derive(Default)]
pub(super) struct OrderIndex {
    orders: BTreeMap<Vec<usize>, (usize, usize)>,
    exact: BTreeMap<(usize, usize), Vec<usize>>,
    by_line: BTreeMap<usize, Vec<usize>>,
    statement_ends: BTreeMap<usize, (usize, usize)>,
    body_spans: Vec<BodySpan>,
}

impl OrderIndex {
    pub(super) fn insert_statement(&mut self, ordinal: usize, code: &[&TokenWithSpan]) {
        self.insert(vec![ordinal], (start_line(code), start_column(code)));
        if let Some(last) = code.last() {
            self.statement_ends.insert(
                ordinal,
                (last.span.end.line as usize, last.span.end.column as usize),
            );
        }
    }

    pub(super) fn statement_end(&self, ordinal: usize) -> Option<(usize, usize)> {
        self.statement_ends.get(&ordinal).copied()
    }
    pub(super) fn insert(&mut self, order: Vec<usize>, pos: (usize, usize)) {
        self.orders.insert(order.clone(), pos);
        self.exact
            .entry(pos)
            .and_modify(|prev| {
                if order < *prev {
                    *prev = order.clone();
                }
            })
            .or_insert_with(|| order.clone());
        self.by_line
            .entry(pos.0)
            .and_modify(|prev| {
                if order < *prev {
                    *prev = order.clone();
                }
            })
            .or_insert(order);
    }

    pub(super) fn push_body_span(&mut self, span: BodySpan) {
        self.body_spans.push(span);
    }

    pub(super) fn get(&self, order: &[usize]) -> Option<&(usize, usize)> {
        self.orders.get(order)
    }

    pub(super) fn exact_order(&self, target: (usize, usize)) -> Option<&[usize]> {
        self.exact.get(&target).map(Vec::as_slice)
    }

    pub(super) fn find(&self, target: (usize, usize)) -> Option<Vec<usize>> {
        self.exact
            .get(&target)
            .cloned()
            .or_else(|| {
                self.body_spans
                    .iter()
                    .find(|span| span.start <= target && target <= span.end)
                    .map(|span| span.order.clone())
            })
            .or_else(|| self.by_line.get(&target.0).cloned())
    }
}

pub(super) fn body_span(
    outer: &TokenWithSpan,
    prefix_len: usize,
    code: &[&TokenWithSpan],
    order: Vec<usize>,
) -> BodySpan {
    let start = body_offset(outer, prefix_len, code.first().copied());
    let end = code
        .last()
        .map_or(start, |last| body_end(outer, prefix_len, last));
    BodySpan { start, end, order }
}

fn body_offset(
    outer: &TokenWithSpan,
    prefix_len: usize,
    token: Option<&TokenWithSpan>,
) -> (usize, usize) {
    let line = token.map_or(1, |t| t.span.start.line as usize);
    let col = token.map_or(0, |t| t.span.start.column as usize);
    let column = if line == 1 {
        outer.span.start.column as usize + prefix_len + col - 1
    } else {
        col
    };
    (outer.span.start.line as usize + line - 1, column)
}

fn body_end(outer: &TokenWithSpan, prefix_len: usize, token: &TokenWithSpan) -> (usize, usize) {
    let line = token.span.end.line as usize;
    let col = token.span.end.column as usize;
    let column = if line == 1 {
        outer.span.start.column as usize + prefix_len + col - 1
    } else {
        col
    };
    (outer.span.start.line as usize + line - 1, column)
}

pub(super) fn word(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

pub(super) fn table_head_foreign(tokens: &[&TokenWithSpan], at: usize) -> Option<(bool, usize)> {
    let mut cursor = at + 1;
    let mut foreign = false;
    while let Some(token) = tokens.get(cursor) {
        if word(token, "FOREIGN") {
            foreign = true;
        } else if !["GLOBAL", "LOCAL", "TEMP", "TEMPORARY", "UNLOGGED"]
            .iter()
            .any(|value| word(token, value))
        {
            break;
        }
        cursor += 1;
    }
    tokens
        .get(cursor)
        .is_some_and(|token| word(token, "TABLE"))
        .then_some((foreign, cursor + 1))
}

pub(super) fn object_name(tokens: &[&TokenWithSpan], mut cursor: usize) -> (String, usize) {
    let mut parts = Vec::new();
    while let Some(Token::Word(word)) = tokens.get(cursor).map(|t| &t.token) {
        parts.push(if word.quote_style.is_some() {
            word.value.clone()
        } else {
            word.value.to_ascii_lowercase()
        });
        cursor += 1;
        if !matches!(tokens.get(cursor).map(|t| &t.token), Some(Token::Period)) {
            break;
        }
        cursor += 1;
    }
    (parts.join("."), cursor)
}
