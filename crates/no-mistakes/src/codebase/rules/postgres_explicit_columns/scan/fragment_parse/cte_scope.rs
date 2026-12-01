use super::super::fragment_ast::FragmentStar;
use super::{is_kw, next_code, tokenize};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

mod headers;
use headers::{
    consume_expected_cte, consume_with, consume_with_comma, is_main_query_start, push_unique,
};

#[derive(Clone, Default)]
struct CteFrame {
    ctes_in_scope: Vec<String>,
    in_with: bool,
    with_recursive: bool,
    expecting_cte: bool,
    pending_cte: Option<String>,
    completing_cte: Option<String>,
}

struct CteScopeTracker {
    frames: Vec<CteFrame>,
}

impl CteScopeTracker {
    fn new() -> Self {
        Self {
            frames: vec![CteFrame::default()],
        }
    }

    fn has_any_cte(&self) -> bool {
        self.frames.iter().any(|f| {
            !f.ctes_in_scope.is_empty()
                || f.in_with
                || f.pending_cte.is_some()
                || f.completing_cte.is_some()
        })
    }

    fn visible_ctes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for frame in &self.frames {
            for cte in &frame.ctes_in_scope {
                push_unique(&mut out, cte.clone());
            }
        }
        out
    }

    fn clear_nested_ctes(&mut self) {
        for (depth, frame) in self.frames.iter_mut().enumerate().skip(1) {
            let top_level_cte = (depth == 1).then(|| frame.completing_cte.take()).flatten();
            *frame = CteFrame {
                completing_cte: top_level_cte,
                ..Default::default()
            };
        }
    }

    fn feed_tokens(&mut self, tokens: &[TokenWithSpan], limit: usize) {
        let mut index = 0;
        while let Some((i, token)) = next_code(tokens, index) {
            if i >= limit {
                break;
            }
            index = self.step(tokens, i, token);
        }
    }

    fn feed_until(&mut self, tokens: &[TokenWithSpan], mut index: usize, stop: Location) -> usize {
        while let Some((i, token)) = next_code(tokens, index) {
            if token.span.start >= stop {
                return i;
            }
            index = self.step(tokens, i, token);
        }
        tokens.len()
    }

    fn step(&mut self, tokens: &[TokenWithSpan], i: usize, token: &TokenWithSpan) -> usize {
        if self.step_delimiter(token) {
            return i + 1;
        }
        if is_raw_hole_token(token) {
            self.clear_nested_ctes();
            return i + 1;
        }
        let current = self.frames.last_mut().expect("frame stack non-empty");
        if current.pending_cte.is_some() {
            if is_kw(token, Keyword::NOT) || is_kw(token, Keyword::MATERIALIZED) {
                return i + 1;
            }
            current.pending_cte = None;
            current.in_with = false;
        }
        if current.expecting_cte {
            current.expecting_cte = false;
            if let Some(next) = consume_expected_cte(current, tokens, i, token) {
                return next;
            }
            current.in_with = false;
        }
        if is_kw(token, Keyword::WITH) {
            return consume_with(current, tokens, i + 1);
        }
        if current.in_with && matches!(token.token, Token::Comma) {
            return consume_with_comma(current, tokens, i + 1);
        }
        if current.in_with && is_main_query_start(token) {
            current.in_with = false;
            current.with_recursive = false;
        }
        i + 1
    }

    fn step_delimiter(&mut self, token: &TokenWithSpan) -> bool {
        match token.token {
            Token::SemiColon if self.frames.len() == 1 => {
                self.frames[0] = CteFrame::default();
                true
            }
            Token::LParen => {
                let current = self.frames.last_mut().expect("frame stack non-empty");
                let completing_cte = current.pending_cte.take();
                current.expecting_cte = false;
                self.frames.push(CteFrame {
                    completing_cte,
                    ..Default::default()
                });
                true
            }
            Token::RParen => {
                if self.frames.len() > 1 {
                    if let Some(name) = self.frames.pop().and_then(|f| f.completing_cte) {
                        let parent = self.frames.last_mut().expect("frame stack non-empty");
                        push_unique(&mut parent.ctes_in_scope, name);
                    }
                }
                true
            }
            _ => false,
        }
    }
}

pub(super) fn visible_ctes_at_token(tokens: &[TokenWithSpan], stop_index: usize) -> Vec<String> {
    let mut tracker = CteScopeTracker::new();
    tracker.feed_tokens(tokens, stop_index);
    tracker.visible_ctes()
}

pub(in super::super) fn visible_ctes_for_stars(
    context_sql: &str,
    fragment_sql: &str,
    stars: &[FragmentStar],
    opaque_before: bool,
) -> Vec<Vec<String>> {
    let ctx_tokens = tokenize(context_sql);
    let mut tracker = CteScopeTracker::new();
    tracker.feed_tokens(&ctx_tokens, ctx_tokens.len());
    if opaque_before {
        tracker.clear_nested_ctes();
    }
    if !tracker.has_any_cte() {
        return vec![Vec::new(); stars.len()];
    }
    let frag_tokens = tokenize(fragment_sql);
    let mut order: Vec<usize> = (0..stars.len()).collect();
    order.sort_by_key(|&idx| (stars[idx].line, stars[idx].column));
    let mut result = vec![Vec::new(); stars.len()];
    let mut cursor = 0;
    for idx in order {
        let stop = Location::new(stars[idx].line as u64, stars[idx].column as u64);
        cursor = tracker.feed_until(&frag_tokens, cursor, stop);
        result[idx] = tracker.visible_ctes();
    }
    result
}

fn is_raw_hole_token(token: &TokenWithSpan) -> bool {
    matches!(
        &token.token,
        Token::Word(word) if word.quote_style.is_none() && super::has_raw_hole(&word.value)
    )
}
