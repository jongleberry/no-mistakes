use super::super::fragment_parse::{self, has_raw_hole, StarKey};
use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};
use crate::fx::FxHashMap;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};

/// The stars the joined pieces narrow. `assumed` means the answer rests on SQL
/// the analyzer cannot see (an argument appended inside the select list, or the
/// projection a helper's caller wrote), so a narrowed star is an advisory, not
/// a silent skip, and a star left over is still a definite error.
#[derive(Default)]
pub(super) struct Narrowing {
    pub(super) stars: FxHashMap<StarKey, usize>,
    pub(super) assumed: bool,
    /// Narrowing was attempted: the joined text parsed, so an empty `stars`
    /// means every star was kept, or it did not parse. Refusal leaves it false.
    pub(super) attempted: bool,
    /// The joined text did not parse; only then may each piece be read alone.
    pub(super) unparsed: bool,
}

/// `text` is the pieces joined in order, behind a synthetic `SELECT 1` when
/// `unseen_head` says they continue a statement the caller began.
///
/// An unrecoverable `append` (an `Opaque` marker) or a raw-text interpolation
/// (`sql_placeholder_N`) can add columns, tables, aliases or a predicate on a
/// LATERAL alias (`c IS NOT NULL` needs the whole row), so narrowing stops and
/// each piece is judged alone. The one exception is a marker inside a select
/// list: it is an expression the caller appends, not a clause, so narrowing
/// runs on the visible SQL and its result is reported as an advisory. A bound
/// value (`$N`) is not raw text. See the rule doc, "Split statements".
pub(super) fn narrowing(
    fragments: &[CallSqlFragment],
    text: &str,
    unseen_head: bool,
) -> Narrowing {
    if fragments.iter().any(|f| has_raw_hole(&f.sql)) {
        return Narrowing::default();
    }
    let opaque = fragments
        .iter()
        .any(|f| f.assembly == CallSqlFragmentAssembly::Opaque);
    if opaque && !opaque_only_in_select_lists(fragments, unseen_head) {
        return Narrowing::default();
    }
    let stars = fragment_parse::narrowed_stars(text).or_else(|| {
        opaque.then(|| fragment_parse::narrowed_stars(&with_values(fragments, text)))?
    });
    Narrowing {
        attempted: true,
        unparsed: stars.is_none(),
        stars: stars.unwrap_or_default(),
        assumed: opaque || unseen_head,
    }
}

fn opaque_only_in_select_lists(fragments: &[CallSqlFragment], unseen_head: bool) -> bool {
    let mut head = String::from(if unseen_head { "SELECT 1 " } else { "" });
    for fragment in fragments {
        if fragment.assembly == CallSqlFragmentAssembly::Opaque && !ends_in_select_list(&head) {
            return false;
        }
        head.push_str(&fragment.sql);
        head.push('\n');
    }
    true
}

/// Whether `head` ends inside the projection of a `SELECT`: after the keyword
/// and before the `FROM` that closes it, at any parenthesis depth.
fn ends_in_select_list(head: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, head).tokenize() else {
        return false;
    };
    // Each frame is (in a select list, a parenthesis opened inside one that may
    // be an expression). A `FROM` inside an expression (`EXTRACT(YEAR FROM x)`)
    // does not end the projection; a `SELECT` makes the parenthesis a subquery.
    let mut open = vec![(false, false)];
    let mut after_distinct = false;
    for token in tokens {
        match &token {
            Token::Whitespace(_) => continue,
            Token::LParen => {
                let inside = open.last().is_some_and(|frame| frame.0);
                open.push((inside, inside));
            }
            Token::RParen if open.len() > 1 => {
                open.pop();
            }
            Token::SemiColon => open.iter_mut().for_each(|frame| *frame = (false, false)),
            Token::Word(word) => {
                let top = open.last_mut().expect("depth stack is never empty");
                match word.keyword {
                    Keyword::SELECT => *top = (true, false),
                    Keyword::FROM if !after_distinct && !top.1 => top.0 = false,
                    Keyword::WHERE
                    | Keyword::GROUP
                    | Keyword::HAVING
                    | Keyword::ORDER
                    | Keyword::LIMIT
                        if !top.1 =>
                    {
                        top.0 = false
                    }
                    _ => {}
                }
                after_distinct = word.keyword == Keyword::DISTINCT;
                continue;
            }
            _ => {}
        }
        after_distinct = false;
    }
    open.last().is_some_and(|frame| frame.0)
}

/// `text` with each unrecoverable append read as a `NULL` value, for a hole an
/// expression such as `COALESCE(<hole>, 0)` needs before it parses.
fn with_values(fragments: &[CallSqlFragment], text: &str) -> String {
    let mut out = String::from(&text[..text.len() - joined_len(fragments)]);
    for fragment in fragments {
        let opaque = fragment.assembly == CallSqlFragmentAssembly::Opaque;
        out.push_str(if opaque { "NULL" } else { &fragment.sql });
        out.push('\n');
    }
    out
}

fn joined_len(fragments: &[CallSqlFragment]) -> usize {
    fragments.iter().map(|f| f.sql.len() + 1).sum()
}
