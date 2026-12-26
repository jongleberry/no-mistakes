//! Required fields make an omitted rule family a compile error in the facade.

use super::tsconfig_gate_coverage::TsconfigGateHooks;
use std::sync::OnceLock;

pub struct RuleSet {
    pub tsconfig_gate_coverage: &'static dyn TsconfigGateHooks,
}

static RULES: OnceLock<&'static RuleSet> = OnceLock::new();

pub fn install(rules: &'static RuleSet) {
    RULES.get_or_init(|| rules);
}

pub(crate) fn installed() -> &'static RuleSet {
    RULES
        .get()
        .expect("no rule set is installed: depend on no-mistakes instead of no-mistakes-core")
}

// Unit tests link the core directly. Compile the production adapter against
// this test crate so it sees the same instrumented SourceStore as the tests.
#[cfg(test)]
#[path = "../../../../no-mistakes-cli/src/registration/mod.rs"]
mod registration;
