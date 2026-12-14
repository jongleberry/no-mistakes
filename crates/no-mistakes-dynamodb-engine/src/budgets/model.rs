use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

/// Provenance of metrics fed to DynamoDB budget analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DynamoMetricSource {
    Simulated,
    Measured,
}

/// Aggregated consumed capacity, remaining `unknown` when omitted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "status", content = "value", rename_all = "camelCase")]
pub enum DynamoCapacityTotal {
    Known(f64),
    #[default]
    Unknown,
}

/// Supported injected fault / contention scenario classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynamoFaultKind {
    TransactionConflict,
    Throttling,
    PartialBatch,
    StaleIndexRead,
    DuplicateDelivery,
}

/// One sanitized DynamoDB operation / contention metric event.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DynamoMetricEvent {
    #[serde(default = "default_unknown_op")]
    pub operation: String,
    #[serde(default = "default_one")]
    pub requests: u64,
    #[serde(default = "default_one")]
    pub pages: u64,
    #[serde(default)]
    pub retries: u64,
    #[serde(default, alias = "evaluatedItems")]
    pub scanned_count: u64,
    #[serde(default, alias = "returnedItems")]
    pub count: u64,
    #[serde(default)]
    pub visible_rows: Option<u64>,
    #[serde(default)]
    pub read_capacity_units: Option<f64>,
    #[serde(default)]
    pub write_capacity_units: Option<f64>,
    #[serde(default)]
    pub fault: Option<DynamoFaultKind>,
    #[serde(default)]
    pub retry_bounded: Option<bool>,
    #[serde(default)]
    pub lost_updates: u64,
    #[serde(default)]
    pub duplicate_effects: u64,
}

fn default_unknown_op() -> String {
    "unknown".to_owned()
}

fn default_one() -> u64 {
    1
}

/// One scenario record inside a sanitized DynamoDB metrics file.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DynamoMetricsScenarioInput {
    pub scenario: String,
    pub source: DynamoMetricSource,
    #[serde(default)]
    pub cardinality: Option<u64>,
    #[serde(default)]
    pub events: Vec<DynamoMetricEvent>,
}

/// Sanitized top-level metrics file loaded for budget checks.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DynamoMetricsInput {
    #[serde(default)]
    pub scenarios: Vec<DynamoMetricsScenarioInput>,
}

/// Cost, amplification, and contention budget thresholds for scenarios.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DynamoScenarioBudget {
    #[serde(default)]
    pub scenario: Option<String>,
    #[serde(default)]
    pub max_requests: Option<u64>,
    #[serde(default)]
    pub max_pages: Option<u64>,
    #[serde(default)]
    pub max_retries: Option<u64>,
    #[serde(default)]
    pub max_evaluated_items: Option<u64>,
    #[serde(default)]
    pub max_scan_to_visible_ratio: Option<f64>,
    #[serde(default)]
    pub max_read_capacity_units: Option<f64>,
    #[serde(default)]
    pub max_write_capacity_units: Option<f64>,
    #[serde(default)]
    pub require_capacity_known: bool,
    #[serde(default)]
    pub required_faults: Vec<DynamoFaultKind>,
    #[serde(default)]
    pub allow_unbounded_fault_retries: bool,
    #[serde(default)]
    pub allow_lost_updates: bool,
    #[serde(default)]
    pub allow_duplicate_effects: bool,
}

/// Options for `dynamodb-access-budgets` rule and `dynamodb budgets` command.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DynamodbAccessBudgetsOptions {
    #[serde(default)]
    pub metrics_paths: Vec<String>,
    #[serde(default)]
    pub metrics: Option<DynamoMetricsInput>,
    #[serde(default)]
    pub budgets: Vec<DynamoScenarioBudget>,
    #[serde(default)]
    pub default_budget: Option<DynamoScenarioBudget>,
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

impl DynamodbAccessBudgetsOptions {
    pub fn validate(&self) -> Result<()> {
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

/// Aggregated metrics summary for one scenario.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoScenarioSummary {
    pub file: String,
    pub scenario: String,
    pub source: DynamoMetricSource,
    pub cardinality: Option<u64>,
    pub requests: u64,
    pub pages: u64,
    pub retries: u64,
    pub evaluated_items: u64,
    pub returned_items: u64,
    pub visible_rows: u64,
    pub scan_to_visible_ratio: Option<f64>,
    pub read_capacity_units: DynamoCapacityTotal,
    pub write_capacity_units: DynamoCapacityTotal,
    pub observed_faults: Vec<DynamoFaultKind>,
    pub unbounded_retry_faults: u64,
    pub lost_updates: u64,
    pub duplicate_effects: u64,
    #[serde(skip)]
    pub(super) partial: super::DynamoPartialTelemetry,
}

/// One structured budget or contention invariant violation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamoBudgetViolation {
    pub file: String,
    pub scenario: String,
    pub target: String,
    pub message: String,
}

/// Full report returned by `no-mistakes dynamodb budgets` and `dynamodbBudgets`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamodbBudgetsReport {
    pub scenarios: Vec<DynamoScenarioSummary>,
    pub violations: Vec<DynamoBudgetViolation>,
}
