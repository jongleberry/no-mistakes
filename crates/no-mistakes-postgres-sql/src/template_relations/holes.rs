//! Stand-ins for the interpolations of a template.
use crate::parse::lex_postgres_tokens;
use sqlparser::tokenizer::Token;

mod joins;
mod value;
mod whole;

pub use joins::FragmentEdges;
pub(super) use value::{fits_value, takes_value};

/// One `${…}` of a template.
#[derive(Debug, Clone, Copy, Default)]
pub struct TemplateHole {
    /// Every SQL text the expression can be is read somewhere in this file: a
    /// trusted template or `""`, also behind a conditional, a `const` alias or
    /// an `.append()` call.
    pub known_fragment: bool,
    /// How a known fragment meets the text around it.
    pub edges: FragmentEdges,
    /// Lines the expression spans beyond its first.
    pub newlines: u32,
}

/// A template as one SQL text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderedTemplate {
    pub sql: String,
    /// An unread interpolation can add clauses or be a whole one.
    pub unread: bool,
}

/// Words that stand right before a relation name. A statement fragment of this
/// file can follow some of them, as after `EXPLAIN ANALYZE`.
const NAME_BEFORE: &[&str] = &[
    "analyze",
    "cluster",
    "concurrently",
    "copy",
    "freeze",
    "full",
    "inherit",
    "lock",
    "of",
    "partition",
    "references",
    "truncate",
    "vacuum",
    "verbose",
    "view",
];
/// Join `quasis` around `holes`; `quasis` has one more item than `holes`. A
/// hole in a value or name position becomes `sql_placeholder_N`. One where
/// only more SQL fits is left out. Either way, unread text that may be a
/// clause is reported.
pub fn render_template(quasis: &[String], holes: &[TemplateHole]) -> RenderedTemplate {
    let mut rendered = RenderedTemplate::default();
    for (index, quasi) in quasis.iter().enumerate() {
        rendered.sql.push_str(quasi);
        let Some(hole) = holes.get(index) else {
            continue;
        };
        let after = &quasis[index + 1];
        let (before, next) = (quasi.chars().last(), after.chars().next());
        let glued = joins::glued(hole, before, next);
        // What follows a leading fragment is completed from its own first word.
        let left_out = hole.known_fragment && whole::leads_known(&rendered.sql, after);
        let named = !hole.known_fragment && names_relation(&rendered.sql);
        if !left_out && (glued || named || takes_value(&rendered.sql, after)) {
            rendered.unread |= !glued
                && !hole.known_fragment
                && (whole::is_clause(&rendered.sql, after)
                    || whole::leads_query(&rendered.sql, after));
            rendered
                .sql
                .push_str(&format!("sql_placeholder_{}", index + 1));
        } else {
            // A fragment that is always empty leaves the text around it joined.
            if !(hole.known_fragment && hole.edges.empty) {
                rendered.sql.push(' ');
            }
            rendered.unread |= !hole.known_fragment;
        }
        rendered
            .sql
            .extend(std::iter::repeat_n('\n', hole.newlines as usize));
    }
    rendered
}

pub(super) fn words(sql: &str) -> (Vec<Token>, bool) {
    let (tokens, error) = lex_postgres_tokens(sql);
    let words = tokens
        .into_iter()
        .map(|token| token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    (words, error.is_some())
}

fn names_relation(before: &str) -> bool {
    names_next_relation(&words(before).0)
}

pub(super) fn names_next_relation(before: &[Token]) -> bool {
    matches!(before.last(), Some(Token::Word(word))
        if word.quote_style.is_none()
            && NAME_BEFORE.contains(&word.value.to_ascii_lowercase().as_str()))
}
