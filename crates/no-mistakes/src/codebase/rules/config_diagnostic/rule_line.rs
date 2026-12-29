use super::ConfigAnchor;
use no_mistakes_rule_kernel::config::rules::RuleDef;

impl ConfigAnchor {
    /// The line of the rule entry, for a finding about the whole rule. A disable
    /// comment above the entry covers it whatever options are written.
    #[doc(hidden)]
    pub fn rule_line(&self) -> usize {
        let (Some(locations), Some(rule)) = (&self.locations, &self.rule_path) else {
            return 1;
        };
        RuleDef::ID_KEYS
            .into_iter()
            .find_map(|key| locations.line(&rule.clone().key(key)))
            .or_else(|| locations.line(rule))
            .unwrap_or(1)
    }
}
