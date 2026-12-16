use super::model::DynamodbAccessBudgetsOptions;
use anyhow::{ensure, Result};

impl DynamodbAccessBudgetsOptions {
    pub fn validate(&self) -> Result<()> {
        let mut names = std::collections::HashSet::new();
        for name in self.budgets.iter().filter_map(|b| b.scenario.as_deref()) {
            ensure!(
                names.insert(name),
                "Duplicate DynamoDB budget for scenario `{name}`. Combine its limits and requiredFaults in one budget."
            );
        }
        for b in self.budgets.iter().chain(self.default_budget.iter()) {
            if let Some(ratio) = b.max_scan_to_visible_ratio {
                ensure!(ratio > 0.0, "maxScanToVisibleRatio must be positive");
            }
            if let Some(rcu) = b.max_read_capacity_units {
                ensure!(rcu >= 0.0, "maxReadCapacityUnits must be non-negative");
            }
            if let Some(wcu) = b.max_write_capacity_units {
                ensure!(wcu >= 0.0, "maxWriteCapacityUnits must be non-negative");
            }
        }
        Ok(())
    }
}
