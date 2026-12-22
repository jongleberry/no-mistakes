use super::{CspDirective, CspFacts};
use std::path::PathBuf;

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

    pub(crate) fn expand(&self, facts: &impl CspFacts) -> Option<Vec<String>> {
        self.expand_inner(facts, 0)
    }

    /// Expands a `Concat` left-to-right, preserving any finite prefix accumulated
    /// before an unresolvable imported part so static origin prefixes are still checked.
    pub(crate) fn expand_with_prefix_fallback(&self, facts: &impl CspFacts) -> PrefixExpand {
        let Self::Concat(parts) = self else {
            return match self.expand(facts) {
                Some(values) => PrefixExpand::Full(values),
                None => PrefixExpand::Failed,
            };
        };
        let mut acc = vec![String::new()];
        let mut any_resolved = false;
        for part in parts {
            let Some(next) = part.expand_inner(facts, 1) else {
                return if any_resolved {
                    PrefixExpand::PartialPrefix(acc)
                } else {
                    PrefixExpand::Failed
                };
            };
            let Some(combined) = combine_concat(&acc, &next) else {
                return PrefixExpand::Failed;
            };
            acc = combined;
            any_resolved = true;
        }
        PrefixExpand::Full(acc)
    }

    fn expand_inner(&self, facts: &impl CspFacts, depth: usize) -> Option<Vec<String>> {
        if depth >= MAX_EVAL_DEPTH {
            return None;
        }
        match self {
            Self::Values(values) => {
                (values.len() <= MAX_FINITE_ALTERNATIVES).then(|| values.clone())
            }
            Self::Imported {
                module,
                export_name,
            } => {
                let values = facts
                    .get(module)?
                    .origins
                    .const_finite_string_exports
                    .get(export_name)?;
                (values.len() <= MAX_FINITE_ALTERNATIVES).then(|| values.clone())
            }
            Self::Concat(parts) => {
                let mut acc = vec![String::new()];
                for part in parts {
                    let next = part.expand_inner(facts, depth + 1)?;
                    acc = combine_concat(&acc, &next)?;
                }
                Some(acc)
            }
            Self::Choice(arms) => {
                let mut acc = Vec::new();
                for arm in arms {
                    let next = arm.expand_inner(facts, depth + 1)?;
                    acc = combine_choice(acc, next)?;
                }
                (!acc.is_empty()).then_some(acc)
            }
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
