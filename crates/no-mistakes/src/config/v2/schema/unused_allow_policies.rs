use super::DisableDirectivePolicy;
use dashmap::DashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct UnusedAllowKey {
    file: String,
    line: usize,
    import: Option<String>,
    target: Option<String>,
    message: String,
}

impl UnusedAllowKey {
    fn from_finding(finding: &RuleFinding) -> Self {
        Self {
            file: finding.file.clone(),
            line: finding.line,
            import: finding.import.clone(),
            target: finding.target.clone(),
            message: finding.message.clone(),
        }
    }
}

/// Request-scoped per-application unused-allow policy attribution.
///
/// Equality ignores recorded findings so two configs compare by declared settings.
#[derive(Clone, Debug, Default)]
pub struct UnusedAllowPolicies(Arc<OnceLock<DashMap<UnusedAllowKey, DisableDirectivePolicy>>>);

impl PartialEq for UnusedAllowPolicies {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl DisableDirectivePolicy {
    pub(crate) fn stricter(self, other: Self) -> Self {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }

    fn rank(self) -> u8 {
        match self {
            Self::Ignore => 0,
            Self::Advise => 1,
            Self::Report => 2,
        }
    }
}

impl UnusedAllowPolicies {
    pub(crate) fn record(&self, finding: &RuleFinding, policy: DisableDirectivePolicy) {
        let map = self.0.get_or_init(DashMap::new);
        let key = UnusedAllowKey::from_finding(finding);
        map.entry(key)
            .and_modify(|existing| *existing = existing.stricter(policy))
            .or_insert(policy);
    }

    pub(crate) fn policy_for(&self, finding: &RuleFinding) -> Option<DisableDirectivePolicy> {
        let map = self.0.get()?;
        map.get(&UnusedAllowKey::from_finding(finding))
            .map(|entry| *entry)
    }
}
