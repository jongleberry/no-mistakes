use super::{Certainty, ExactSelector};
use std::collections::BTreeMap;

/// The occurrences of one string that another can collide with. Two evaluations
/// of one helper or map may give different strings, so they do not.
pub(super) fn repeated(selectors: Vec<ExactSelector<'_>>) -> Vec<ExactSelector<'_>> {
    let source = selectors[0].origin.map(|origin| &origin.source);
    let one_source = source.is_some()
        && selectors
            .iter()
            .all(|selector| selector.origin.map(|origin| &origin.source) == source);
    if !one_source {
        return selectors;
    }
    let mut evaluations = BTreeMap::<&str, usize>::new();
    for origin in selectors.iter().filter_map(|selector| selector.origin) {
        *evaluations.entry(origin.site.as_str()).or_default() += 1;
    }
    selectors
        .into_iter()
        .filter(|selector| {
            selector
                .origin
                .is_some_and(|origin| evaluations[origin.site.as_str()] > 1)
        })
        .collect()
}

/// What the occurrences of one string prove about each other.
pub(super) struct Shared<'s> {
    sure: usize,
    evaluations: BTreeMap<(&'s str, &'s str), usize>,
}

impl<'s> Shared<'s> {
    pub(super) fn of(selectors: &[ExactSelector<'s>]) -> Self {
        let mut shared = Self {
            sure: 0,
            evaluations: BTreeMap::new(),
        };
        for selector in selectors {
            shared.sure += usize::from(selector.certainty == Certainty::Sure);
            if let Some(evaluation) = readable_evaluation(selector) {
                *shared.evaluations.entry(evaluation).or_default() += 1;
            }
        }
        shared
    }

    /// Another element surely gets this string too, or gets the result of the
    /// same call, whichever of its strings that is.
    pub(super) fn is_definite(&self, selector: &ExactSelector<'s>) -> bool {
        (selector.certainty == Certainty::Sure && self.sure > 1)
            || readable_evaluation(selector)
                .is_some_and(|evaluation| self.evaluations[&evaluation] > 1)
    }
}

fn readable_evaluation<'s>(selector: &ExactSelector<'s>) -> Option<(&'s str, &'s str)> {
    selector
        .origin
        .filter(|_| selector.certainty != Certainty::Partial)
        .map(|origin| (origin.source.as_str(), origin.site.as_str()))
}
