use super::CspDirective;
use std::path::PathBuf;

mod expand;

/// Matches the repository's finite-variant ceiling (`MAX_EMBEDDED_SQL_VARIANTS`).
pub(crate) const MAX_FINITE_ALTERNATIVES: usize = 16;
pub(crate) const MAX_EVAL_DEPTH: usize = 16;

#[derive(Clone)]
pub(crate) enum FiniteExpr {
    Values(Vec<String>),
    Imported {
        module: PathBuf,
        export_name: String,
    },
    Concat(Vec<FiniteExpr>),
    Choice(Vec<FiniteExpr>),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ExpandResult {
    Values(Vec<String>),
    Overflow,
    Unknown,
}

pub(crate) enum PrefixExpand {
    Full(Vec<String>),
    PartialPrefix(Vec<String>),
    Failed,
}

pub(crate) struct DeferredUrl {
    pub(crate) line: usize,
    pub(crate) directive: CspDirective,
    pub(crate) expr: FiniteExpr,
    pub(crate) prefix_only: bool,
}

impl FiniteExpr {
    pub(crate) fn literal(text: String) -> Self {
        Self::Values(vec![text])
    }

    pub(crate) fn as_local(&self) -> Option<&[String]> {
        match self {
            Self::Values(values) => Some(values),
            _ => None,
        }
    }

    pub(crate) fn concat(left: Self, right: Self) -> Option<Self> {
        match (left, right) {
            (Self::Values(lhs), Self::Values(rhs)) => combine_concat(&lhs, &rhs).map(Self::Values),
            (Self::Concat(mut parts), Self::Concat(more)) => {
                parts.extend(more);
                Some(Self::Concat(parts))
            }
            (Self::Concat(mut parts), other) => {
                parts.push(other);
                Some(Self::Concat(parts))
            }
            (other, Self::Concat(mut parts)) => {
                parts.insert(0, other);
                Some(Self::Concat(parts))
            }
            (lhs, rhs) => Some(Self::Concat(vec![lhs, rhs])),
        }
    }

    pub(crate) fn choice(left: Self, right: Self) -> Option<Self> {
        match (left, right) {
            (Self::Values(lhs), Self::Values(rhs)) => combine_choice(lhs, rhs).map(Self::Values),
            (Self::Choice(mut arms), Self::Choice(more)) => {
                arms.extend(more);
                Some(Self::Choice(arms))
            }
            (Self::Choice(mut arms), other) => {
                arms.push(other);
                Some(Self::Choice(arms))
            }
            (other, Self::Choice(mut arms)) => {
                arms.insert(0, other);
                Some(Self::Choice(arms))
            }
            (lhs, rhs) => Some(Self::Choice(vec![lhs, rhs])),
        }
    }
}

pub(crate) fn combine_choice(mut left: Vec<String>, right: Vec<String>) -> Option<Vec<String>> {
    for value in right {
        if left.contains(&value) {
            continue;
        }
        if left.len() >= MAX_FINITE_ALTERNATIVES {
            return None;
        }
        left.push(value);
    }
    Some(left)
}

pub(crate) fn combine_concat(left: &[String], right: &[String]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for lhs in left {
        for rhs in right {
            let mut combined = String::with_capacity(lhs.len() + rhs.len());
            combined.push_str(lhs);
            combined.push_str(rhs);
            if out.contains(&combined) {
                continue;
            }
            if out.len() >= MAX_FINITE_ALTERNATIVES {
                return None;
            }
            out.push(combined);
        }
    }
    Some(out)
}
