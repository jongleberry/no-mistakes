//! A statement with parts that are not read, or without its end. Each gap gets
//! a stand-in that fits where it is, so the parser reads the text around it.
use super::holes::words;
use super::{sql_template_relations, SqlTemplateRelations, OUTER};
use sqlparser::tokenizer::Token;

mod cursor;
mod stand_in;
use cursor::Cursor;
use stand_in::stand_in;

/// Marks a part of a joined text that is not read. It is wider than every
/// stand-in, so a position in the text holds whatever replaces the mark.
pub const UNREAD_PART: &str = "\u{1FFFE}                                        \u{1FFFE}";

/// How the gaps of a text are filled.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fill {
    /// With what fits after the words before the gap, or with nothing.
    Fit,
    /// With a name, unless the gap is written against one.
    Name,
    /// With a name that takes in what is written against the gap. A text that
    /// parsed with a mark as part of a name parses with this.
    Joined,
}

/// What can follow the text of a statement that stops early.
const ENDS: &[&str] = &["", " SELECT 1", " SET __nm_outer = __nm_outer"];

/// Relations that `sql` names around its unread parts, also when only text
/// added to its end would complete it. Nothing is said about the unread parts,
/// so the caller has to report them.
pub fn sql_partial_relations(sql: &str) -> Option<SqlTemplateRelations> {
    completed(sql, Fill::Fit).or_else(|| {
        // Without a gap there is nothing to fill in another way.
        (sql.contains(UNREAD_PART)).then(|| completed(sql, Fill::Name))?
    })
}

fn completed(sql: &str, how: Fill) -> Option<SqlTemplateRelations> {
    let filled = fill(sql, how);
    if let Some(found) = sql_template_relations(&filled) {
        return Some(found);
    }
    let (tokens, quoted) = words(&filled);
    // The DML recovery parser validates target subscripts but hides their
    // expressions. Keep these rows partial: a selector can itself read a table.
    if !quoted && tokens.contains(&Token::LBracket) {
        let recovered = crate::parse::parse_postgres_sql_with_function_sources(&filled);
        if let [item] = recovered.as_slice() {
            if item.complete
                && matches!(
                    item.statement,
                    sqlparser::ast::Statement::Insert(_) | sqlparser::ast::Statement::Update(_)
                )
            {
                return Some(super::visitor::collect(std::slice::from_ref(
                    &item.statement,
                )));
            }
        }
    }
    let end = format!("{filled}{}", gap(&filled, &tokens, quoted, None, '\n'));
    let end = format!("{end}{}", closers(&end)?);
    ENDS.iter()
        .find_map(|rest| sql_template_relations(&format!("{end}{rest}")))
}

/// Replace each gap, and blank each generated value that stands where only a
/// clause fits. The text keeps its width.
pub(super) fn fill(sql: &str, how: Fill) -> String {
    let mut out = String::with_capacity(sql.len());
    let mut cursor = Cursor::new(sql);
    let mut written = 0;
    for (at, part) in parts(sql) {
        out.push_str(&sql[written..at]);
        cursor.advance(&sql[written..at]);
        written = at + part.len();
        let text = if part == UNREAD_PART {
            let text = match how {
                Fill::Joined => format!("{OUTER:_<0$}", part.chars().count()),
                Fill::Name if !in_name(&out, "") => OUTER.to_string(),
                _ => gap(&out, &cursor.before, cursor.in_token, cursor.next(), ' '),
            };
            if !cursor.in_token {
                cursor.before.extend(words(&text).0);
            }
            text
        } else if in_name(&out, &sql[written..]) || cursor.takes_value() {
            part.to_string()
        } else {
            cursor.skip();
            String::new()
        };
        let width = part.chars().count();
        out.push_str(&format!("{text:width$}"));
        cursor.advance(part);
    }
    out.push_str(&sql[written..]);
    out
}

/// What fills a gap. One inside quotes, or after a name that ends in `_`, is a
/// part of that name, which the stand-in then keeps from being reported.
fn gap(text: &str, before: &[Token], quoted: bool, next: Option<&Token>, apart: char) -> String {
    if text.ends_with('_') || quoted {
        return OUTER.to_string();
    }
    format!("{apart}{}", stand_in(before, next))
}

/// The gaps and generated values of `sql`, and where each starts.
fn parts(sql: &str) -> Vec<(usize, &str)> {
    let gaps = sql.match_indices(UNREAD_PART);
    let values = ["sql_placeholder_", "$"]
        .iter()
        .flat_map(|mark| sql.match_indices(mark))
        .filter_map(|(at, mark)| {
            let digits = sql[at + mark.len()..]
                .bytes()
                .take_while(u8::is_ascii_digit)
                .count();
            (digits > 0).then(|| (at, &sql[at..at + mark.len() + digits]))
        });
    let mut parts: Vec<_> = gaps.chain(values).collect();
    parts.sort_unstable_by_key(|(at, _)| *at);
    parts
}

/// Whether a value here is written against a name.
fn in_name(before: &str, after: &str) -> bool {
    let name = |next: Option<char>| next.is_some_and(|next| next.is_alphanumeric() || next == '_');
    name(before.chars().last()) || name(after.chars().next())
}

/// What closes everything `sql` leaves open. `None` when it closes something
/// it did not open: a text is completed at its end, never at its start.
fn closers(sql: &str) -> Option<String> {
    let mut open = Vec::new();
    for token in words(sql).0 {
        match &token {
            Token::LParen => open.push(")"),
            Token::LBracket => open.push("]"),
            Token::RParen | Token::RBracket => {
                let closes = if token == Token::RParen { ")" } else { "]" };
                (open.pop()? == closes).then_some(())?;
            }
            Token::Word(word) if word.quote_style.is_none() => {
                if word.value.eq_ignore_ascii_case("case") {
                    open.push(" END ");
                } else if word.value.eq_ignore_ascii_case("end") && open.last() == Some(&" END ") {
                    open.pop();
                }
            }
            _ => {}
        }
    }
    Some(open.into_iter().rev().collect())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
