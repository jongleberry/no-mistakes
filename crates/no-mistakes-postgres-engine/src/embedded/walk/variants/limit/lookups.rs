//! A scalar lookup needs FROM and a joined lookup needs JOIN. Index the
//! possible targets of a discarded branch before throwing its text away.
//! Only disjoint buckets prove absence. Matching or unknown pairs stay open
//! for the full SQL check, which owns key normalization and scope.
use crate::embedded::placeholders::{has_raw_hole, INTERNAL_PLACEHOLDER};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer};
use std::collections::BTreeMap;

use super::Recovered;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::embedded::walk) struct Coverage {
    pub disjoint: bool,
    pub source_free: bool,
    // Only numbered parameters and trusted tag binds count as values.
    pub binds: usize,
}

impl Coverage {
    pub(super) fn omitted(values: &[Recovered], retained: &[bool]) -> Self {
        let mut result = Self {
            disjoint: true,
            source_free: true,
            binds: 0,
        };
        for (value, keep) in values.iter().zip(retained) {
            if value.variants_truncated {
                result.disjoint &= value.lookup.disjoint;
                result.source_free &= value.lookup.source_free;
            }
            if !keep {
                result.disjoint &= disjoint(&value.sql, value.lookup.binds);
                result.source_free &= sources(&value.sql).next().is_none();
            }
            if !result.disjoint {
                return Self::default();
            }
        }
        result
    }

    pub(in crate::embedded::walk::variants) fn merge(&mut self, other: &Recovered) {
        if other.variants_truncated {
            self.disjoint &= other.lookup.disjoint;
            self.source_free &= other.lookup.source_free;
        }
        self.binds = self.binds.min(other.lookup.binds);
    }

    pub(in crate::embedded::walk::variants) fn append(left: &Recovered, right: &Recovered) -> Self {
        let binds = left.lookup.binds + right.lookup.binds;
        let mut result = Self {
            binds,
            ..Self::default()
        };
        if left.variants_truncated && !right.variants_truncated {
            result.disjoint =
                left.lookup.disjoint && independent_suffix(&right.sql, right.lookup.binds);
            result.source_free = result.disjoint && left.lookup.source_free;
        } else if right.variants_truncated
            && !left.variants_truncated
            && right.lookup.disjoint
            && right.lookup.source_free
            && (left.sql.is_empty() || left.sql.ends_with(char::is_whitespace))
        {
            // The omitted list items contain neither JOIN nor FROM. A
            // separator prevents the first item completing a split keyword.
            result.disjoint = disjoint(&left.sql, left.lookup.binds);
            result.source_free = result.disjoint && sources(&left.sql).next().is_none();
        }
        result
    }
}

fn opaque(sql: &str, binds: usize) -> bool {
    sql.matches(INTERNAL_PLACEHOLDER).count() != binds
        || has_raw_hole(sql)
        || crate::embedded::helpers::sentinel::contains(sql)
}

// A byte substring count overestimates the number of SQL keywords (including
// strings and comments). Only the SQL tokenizer can refine that upper bound.
fn sources(sql: &str) -> impl Iterator<Item = &[u8]> {
    sql.as_bytes()
        .windows(4)
        .filter(|word| word.eq_ignore_ascii_case(b"from") || word.eq_ignore_ascii_case(b"join"))
}

pub(in crate::embedded::walk::variants) fn independent_suffix(sql: &str, binds: usize) -> bool {
    sql.is_empty()
        || (!sql.starts_with(['r', 'R', 'o', 'O', 'm', 'M', 'i', 'I', 'n', 'N'])
            && !opaque(sql, binds)
            && sources(sql).next().is_none())
}

pub(super) fn disjoint(sql: &str, binds: usize) -> bool {
    if opaque(sql, binds) {
        return false;
    }
    if sources(sql).nth(1).is_none() {
        return true;
    }
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() else {
        return false;
    };
    let words: Vec<_> = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut tables = BTreeMap::<_, Vec<_>>::new();
    for (index, token) in words.iter().enumerate() {
        let Token::Word(word) = token else { continue };
        if !matches!(word.keyword, Keyword::FROM | Keyword::JOIN) {
            continue;
        }
        let tail = &words[index + 1..];
        let [Token::Word(table), next, ..] = tail else {
            return false;
        };
        if table.keyword != Keyword::NoKeyword
            || table.quote_style.is_some()
            || matches!(next, Token::Period | Token::LParen)
        {
            return false;
        }
        let key = if word.keyword == Keyword::JOIN {
            joined_column(tail)
        } else {
            None
        };
        let keys = tables.entry(table.value.to_ascii_lowercase()).or_default();
        if keys
            .iter()
            .any(|other: &Option<String>| key.is_none() || other.is_none() || *other == key)
        {
            return false;
        }
        keys.push(key);
    }
    true
}

// Only a complete, single equality with the joined alias on the left.
// Additional predicates, quoted names and USING need the full normalizer.
fn joined_column(tail: &[&Token]) -> Option<String> {
    let [_, Token::Word(alias), Token::Word(on), Token::Word(lhs), Token::Period, Token::Word(column), Token::Eq, Token::Word(rhs), Token::Period, Token::Word(_), Token::Word(end), ..] =
        tail
    else {
        return None;
    };
    (on.keyword == Keyword::ON
        && matches!(end.keyword, Keyword::JOIN | Keyword::WHERE)
        && column.quote_style.is_none()
        && [alias, lhs, rhs]
            .iter()
            .all(|word| word.quote_style.is_none() && word.keyword == Keyword::NoKeyword)
        && alias.value.eq_ignore_ascii_case(&lhs.value)
        && !alias.value.eq_ignore_ascii_case(&rhs.value))
    .then(|| column.value.to_ascii_lowercase())
}
