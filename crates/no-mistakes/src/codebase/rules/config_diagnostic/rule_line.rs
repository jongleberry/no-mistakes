use super::ConfigAnchor;

impl ConfigAnchor {
    /// The line of the rule entry, for a finding about the whole rule. A disable
    /// comment above the entry covers it whatever options are written.
    pub(crate) fn rule_line(&self) -> usize {
        let (Some(locations), Some(rule)) = (&self.locations, &self.rule_path) else {
            return 1;
        };
        locations
            .line(&rule.clone().key("rule"))
            .or_else(|| locations.line(rule))
            .unwrap_or(1)
    }
}
