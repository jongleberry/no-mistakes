//! Source locations for diagnostics only. A call and its receiver can start
//! at the same byte. Never use this index to infer a path or ownership.
use super::PathProvenance;
use oxc_ast::ast::CallExpression;
use oxc_span::{GetSpan, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayCall {
    offset: u32,
    callee: Box<str>,
    arguments: [Span; 2],
}

impl PathProvenance {
    pub(super) fn record_display_call(&mut self, call: &CallExpression<'_>) {
        let Some(callee) = crate::extract::simple_callee_name(&call.callee) else {
            return;
        };
        self.display_calls.push(DisplayCall {
            offset: call.span.start,
            callee: callee.into_boxed_str(),
            arguments: std::array::from_fn(|i| {
                call.arguments.get(i).map_or(Span::default(), GetSpan::span)
            }),
        });
    }

    pub(super) fn sort_display_calls(&mut self) {
        self.display_calls.sort_unstable_by_key(|call| call.offset);
    }

    /// Require a unique match, including when the same method is chained twice.
    pub fn display_arguments(
        &self,
        source: &str,
        offset: u32,
        callee: &str,
    ) -> Option<[Option<String>; 2]> {
        let start = self
            .display_calls
            .partition_point(|call| call.offset < offset);
        let mut matches = self.display_calls[start..]
            .iter()
            .take_while(|call| call.offset == offset)
            .filter(|call| call.callee.as_ref() == callee);
        let call = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        Some(call.arguments.map(|span| {
            let raw = source.get(span.start as usize..span.end as usize)?;
            let (mut text, truncated) = excerpt(raw);
            if truncated {
                text.push('…');
            }
            (!text.is_empty()).then_some(text)
        }))
    }
}

/// Argument text is cut at this many bytes, on a char boundary.
const ARG_TEXT_LIMIT: usize = 80;

pub(super) fn excerpt(raw: &str) -> (String, bool) {
    let mut text = String::with_capacity(raw.len().min(ARG_TEXT_LIMIT));
    let mut words = raw.split_whitespace();
    while let Some(word) = words.next() {
        if !text.is_empty() {
            text.push(' ');
        }
        let remaining = ARG_TEXT_LIMIT - text.len();
        if word.len() >= remaining {
            text.push_str(&word[..word.floor_char_boundary(remaining)]);
            return (text, word.len() > remaining || words.next().is_some());
        }
        text.push_str(word);
    }
    (text, false)
}
