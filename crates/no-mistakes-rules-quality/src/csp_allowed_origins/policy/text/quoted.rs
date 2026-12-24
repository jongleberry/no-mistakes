use super::HeaderName;
use std::ops::Range;

/// The quoted parts of a line.
#[derive(Default)]
pub(super) struct Quoted<'a> {
    /// Each part with the range it covers with its quotes.
    pub(super) fragments: Vec<(Range<usize>, &'a str)>,
    /// The quote that does not close on the line.
    pub(super) open: Option<OpenQuote<'a>>,
}

#[derive(Clone, Copy)]
pub(super) struct OpenQuote<'a> {
    pub(super) at: usize,
    pub(super) quote: char,
    pub(super) value: &'a str,
}

pub(super) fn read(line: &str) -> Quoted<'_> {
    let mut quoted = Quoted::default();
    let mut from = 0;
    while let Some((at, quote)) = next_open(line, from) {
        let value = &line[at + quote.len_utf8()..];
        let Some(len) = find_close(value, quote) else {
            quoted.open = Some(OpenQuote { at, quote, value });
            break;
        };
        from = at + len + 2 * quote.len_utf8();
        quoted.fragments.push((at..from, &value[..len]));
    }
    quoted
}

/// Where `quote` closes. Nginx writes `\'self\'` in single quotes.
pub(super) fn find_close(text: &str, quote: char) -> Option<usize> {
    text.match_indices(quote)
        .map(|(at, _)| at)
        .find(|&at| quote != '\'' || !text[..at].ends_with('\\'))
}

/// A single quote opens a value only after `=` or a header name, because a
/// policy without quotes around it has `'self'`.
fn next_open(line: &str, from: usize) -> Option<(usize, char)> {
    let rest = &line[from..];
    let double = rest.find('"').map(|at| (at, '"'));
    let attribute = rest.find("='").map(|at| (at + 1, '\''));
    let after_name = HeaderName::all_in(rest).find_map(|(_, name)| {
        let gap = &rest[name.end..];
        let value = gap.trim_start();
        let quote = value.chars().next().filter(|ch| matches!(ch, '\'' | '`'))?;
        let at = rest.len() - value.len();
        (at > name.end).then_some((at, quote))
    });
    [double, attribute, after_name]
        .into_iter()
        .flatten()
        .min_by_key(|(at, _)| *at)
        .map(|(at, quote)| (from + at, quote))
}
