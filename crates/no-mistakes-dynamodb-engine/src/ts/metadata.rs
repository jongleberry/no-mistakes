use super::literals::{capture_static_expr, unwrap_ast};
use super::scope::CommandVarEntry;
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::Expression;

// Preserve a known non-item alternative through the same scopes and joins as
// an item request. An empty binding still means we cannot verify the command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CommandKind {
    NonItem,
    Item(DynamoOpKind),
}

impl TsCollector<'_> {
    pub(super) fn eval_command_binding(&self, init: &Expression<'_>) -> CommandVarEntry {
        if self.metadata_command(init) {
            return vec![(CommandKind::NonItem, None)];
        }
        if let Expression::Identifier(id) = unwrap_ast(init) {
            // Only command identity survives aliasing. A mutable item input
            // cannot justify a table-specific exception through another name.
            let mut entries = self.lookup_command_var(id.name.as_str());
            if !entries.is_empty() {
                // Scan is prohibited independently of its input. Other
                // item checks require evidence that the alias cannot supply.
                for (kind, input) in &mut entries {
                    if let CommandKind::Item(op) = kind {
                        if !matches!(op, DynamoOpKind::Scan | DynamoOpKind::PaginateScan) {
                            *op = DynamoOpKind::Unknown;
                        }
                    }
                    *input = None;
                }
                entries.dedup();
                return entries;
            }
        }
        if let Some((op, input)) = self.match_command_new(init) {
            return vec![(
                CommandKind::Item(op),
                input.map(|e| capture_static_expr(e, &self.consts)),
            )];
        }
        self.command_candidate(init)
            .then_some((CommandKind::Item(DynamoOpKind::Unknown), None))
            .into_iter()
            .collect()
    }
}

// Only exempt recognized SDK control-plane operations. Unknown commands and
// PartiQL requests may access items and must still reach analysis policy.
pub(super) fn is_non_item(name: &str) -> bool {
    matches!(
        name,
        "CancelBulkOperationCommand"
            | "CreateBackupCommand"
            | "CreateGlobalTableCommand"
            | "CreateTableCommand"
            | "DeleteBackupCommand"
            | "DeleteResourcePolicyCommand"
            | "DeleteTableCommand"
            | "DescribeBackupCommand"
            | "DescribeBulkOperationCommand"
            | "DescribeContinuousBackupsCommand"
            | "DescribeContributorInsightsCommand"
            | "DescribeEndpointsCommand"
            | "DescribeExportCommand"
            | "DescribeGlobalTableCommand"
            | "DescribeGlobalTableSettingsCommand"
            | "DescribeImportCommand"
            | "DescribeKinesisStreamingDestinationCommand"
            | "DescribeLimitsCommand"
            | "DescribeTableCommand"
            | "DescribeTableReplicaAutoScalingCommand"
            | "DescribeTimeToLiveCommand"
            | "DisableKinesisStreamingDestinationCommand"
            | "EnableKinesisStreamingDestinationCommand"
            | "ExportTableToPointInTimeCommand"
            | "GetResourcePolicyCommand"
            | "ImportTableCommand"
            | "ListBackupsCommand"
            | "ListBulkOperationsCommand"
            | "ListContributorInsightsCommand"
            | "ListExportsCommand"
            | "ListGlobalTablesCommand"
            | "ListImportsCommand"
            | "ListTablesCommand"
            | "ListTagsOfResourceCommand"
            | "PutResourcePolicyCommand"
            | "RestoreTableFromBackupCommand"
            | "RestoreTableToPointInTimeCommand"
            | "TagResourceCommand"
            | "UntagResourceCommand"
            | "UpdateContinuousBackupsCommand"
            | "UpdateContributorInsightsCommand"
            | "UpdateGlobalTableCommand"
            | "UpdateGlobalTableSettingsCommand"
            | "UpdateKinesisStreamingDestinationCommand"
            | "UpdateTableCommand"
            | "UpdateTableReplicaAutoScalingCommand"
            | "UpdateTimeToLiveCommand"
    )
}
