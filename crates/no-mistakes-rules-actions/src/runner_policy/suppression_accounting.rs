use no_mistakes_rule_kernel::suppression::{SuppressedFinding, SuppressionDirectiveKind};
use std::collections::BTreeSet;

pub const COMPACT_REASON: &str = "A runner policy diagnostic matched this directive after the suppression detail budget was exhausted.";

#[derive(Default)]
pub struct SuppressionAccounting {
    used: BTreeSet<(SuppressionDirectiveKind, usize)>,
}

impl SuppressionAccounting {
    pub fn retain(&mut self, record: &mut SuppressedFinding, detailed: bool) -> bool {
        let first = self
            .used
            .insert((record.directive.kind, record.directive.line));
        if detailed {
            true
        } else if first {
            record.reason = COMPACT_REASON.into();
            true
        } else {
            false
        }
    }
}
