use super::{
    combine_choice, combine_concat, ExpandResult, FiniteExpr, PrefixExpand, MAX_EVAL_DEPTH,
    MAX_FINITE_ALTERNATIVES,
};
use crate::csp_allowed_origins::CspFacts;

impl FiniteExpr {
    pub(crate) fn expand(&self, facts: &impl CspFacts) -> Option<Vec<String>> {
        match self.expand_status(facts) {
            ExpandResult::Values(values) => Some(values),
            ExpandResult::Overflow | ExpandResult::Unknown => None,
        }
    }

    pub(crate) fn expand_status(&self, facts: &impl CspFacts) -> ExpandResult {
        self.expand_inner(facts, 0)
    }

    /// Expands a `Concat` left-to-right, preserving any finite prefix accumulated
    /// before an unresolvable imported part so static origin prefixes are still checked.
    pub(crate) fn expand_with_prefix_fallback(&self, facts: &impl CspFacts) -> PrefixExpand {
        let Self::Concat(parts) = self else {
            return match self.expand_status(facts) {
                ExpandResult::Values(values) => PrefixExpand::Full(values),
                ExpandResult::Overflow | ExpandResult::Unknown => PrefixExpand::Failed,
            };
        };
        let mut acc = vec![String::new()];
        let mut any_resolved = false;
        for part in parts {
            let next = match part.expand_inner(facts, 1) {
                ExpandResult::Values(values) => values,
                ExpandResult::Overflow => return PrefixExpand::Failed,
                ExpandResult::Unknown => {
                    return if any_resolved {
                        PrefixExpand::PartialPrefix(acc)
                    } else {
                        PrefixExpand::Failed
                    };
                }
            };
            let Some(combined) = combine_concat(&acc, &next) else {
                return PrefixExpand::Failed;
            };
            acc = combined;
            any_resolved = true;
        }
        PrefixExpand::Full(acc)
    }

    fn expand_inner(&self, facts: &impl CspFacts, depth: usize) -> ExpandResult {
        if depth >= MAX_EVAL_DEPTH {
            return ExpandResult::Overflow;
        }
        match self {
            Self::Values(values) => {
                if values.len() <= MAX_FINITE_ALTERNATIVES {
                    ExpandResult::Values(values.clone())
                } else {
                    ExpandResult::Overflow
                }
            }
            Self::Imported {
                module,
                export_name,
            } => {
                let Some(values) = facts
                    .get(module)
                    .and_then(|f| f.origins.const_finite_string_exports.get(export_name))
                else {
                    return ExpandResult::Unknown;
                };
                if values.len() <= MAX_FINITE_ALTERNATIVES {
                    ExpandResult::Values(values.clone())
                } else {
                    ExpandResult::Overflow
                }
            }
            Self::Concat(parts) => {
                let mut acc = vec![String::new()];
                for part in parts {
                    let next = match part.expand_inner(facts, depth + 1) {
                        ExpandResult::Values(values) => values,
                        other => return other,
                    };
                    let Some(combined) = combine_concat(&acc, &next) else {
                        return ExpandResult::Overflow;
                    };
                    acc = combined;
                }
                ExpandResult::Values(acc)
            }
            Self::Choice(arms) => {
                let mut acc = Vec::new();
                let mut saw_unknown = false;
                for arm in arms {
                    match arm.expand_inner(facts, depth + 1) {
                        ExpandResult::Values(next) => match combine_choice(acc, next) {
                            Some(merged) => acc = merged,
                            None => return ExpandResult::Overflow,
                        },
                        ExpandResult::Overflow => return ExpandResult::Overflow,
                        ExpandResult::Unknown => saw_unknown = true,
                    }
                }
                if saw_unknown || acc.is_empty() {
                    ExpandResult::Unknown
                } else {
                    ExpandResult::Values(acc)
                }
            }
        }
    }
}
