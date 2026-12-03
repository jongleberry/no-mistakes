use super::DisableDirectivePolicy;
use dashmap::DashMap;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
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
pub struct UnusedAllowPolicies(Arc<OnceLock<DashMap<UnusedAllowKey, UnusedAllowEvidence>>>);

#[derive(Debug)]
struct UnusedAllowEvidence {
    policy: DisableDirectivePolicy,
    profiles: BTreeSet<String>,
}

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
            .and_modify(|existing| existing.policy = existing.policy.stricter(policy))
            .or_insert_with(|| UnusedAllowEvidence {
                policy,
                profiles: BTreeSet::new(),
            });
    }

    pub(crate) fn policy_for(&self, finding: &RuleFinding) -> Option<DisableDirectivePolicy> {
        let map = self.0.get()?;
        map.get(&UnusedAllowKey::from_finding(finding))
            .map(|entry| entry.policy)
    }

    pub(crate) fn record_profile(&self, finding: &RuleFinding, profile: &str) {
        if let Some(mut row) = self
            .0
            .get()
            .and_then(|map| map.get_mut(&UnusedAllowKey::from_finding(finding)))
        {
            row.profiles.insert(profile.to_owned());
        }
    }

    pub(crate) fn profiles(&self, finding: &RuleFinding) -> BTreeSet<String> {
        self.0
            .get()
            .and_then(|map| map.get(&UnusedAllowKey::from_finding(finding)))
            .map_or_else(BTreeSet::new, |entry| entry.profiles.clone())
    }
}
