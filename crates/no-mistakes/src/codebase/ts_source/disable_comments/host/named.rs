use super::{HostDirective, Misplacement};
use crate::codebase::ts_source::{listed_rules, named_rule, rule_reason, DisableDirective};

impl HostDirective {
    /// Reads the text after the directive keyword. The first name decides what `check`
    /// suppresses. The other names of a comma-separated list suppress nothing here, so
    /// they are only kept for the audit. Empty without a name.
    pub(in super::super) fn read(
        part: &str,
        directive: DisableDirective,
        misplaced: Option<Misplacement>,
    ) -> Vec<Self> {
        let rule = named_rule(part);
        if rule.is_empty() {
            return Vec::new();
        }
        let first = Self {
            rule: rule.into(),
            reason: rule_reason(part, rule).map(Into::into),
            directive,
            misplaced,
            audited: true,
        };
        let listed = listed_rules(part).map(|name| Self {
            rule: name.into(),
            reason: None,
            directive,
            misplaced: Some(Misplacement::Listed),
            audited: true,
        });
        std::iter::once(first).chain(listed).collect()
    }
}
