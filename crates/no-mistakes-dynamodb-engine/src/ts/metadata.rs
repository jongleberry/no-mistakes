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
    Missing,
    Item(DynamoOpKind),
}

impl TsCollector<'_> {
    pub(super) fn assigned_command(
        &self,
        name: &str,
        rhs: &Expression<'_>,
        fallback: bool,
    ) -> Option<CommandVarEntry> {
        if !fallback {
            return Some(self.eval_command_binding(rhs));
        }
        let mut prior = self.lookup_command_var(name);
        if prior.is_empty() {
            return Some(self.eval_command_binding(rhs));
        }
        if prior.iter().all(|(kind, _)| {
            !matches!(
                kind,
                CommandKind::Missing | CommandKind::Item(DynamoOpKind::Unknown)
            )
        }) {
            return None;
        }
        let next = self.eval_command_binding(rhs);
        if !next.is_empty() {
            prior.retain(|(kind, _)| *kind != CommandKind::Missing);
            super::command_join::merge_alternatives(&mut prior, &next);
        }
        Some(prior)
    }

    pub(super) fn eval_command_binding(&self, init: &Expression<'_>) -> CommandVarEntry {
        if self.metadata_command(init) {
            return vec![(CommandKind::NonItem, None)];
        }
        if let Expression::Identifier(id) = unwrap_ast(init) {
            // Only command identity survives aliasing. A mutable item input
            // cannot justify a table-specific exception through another name.
            let mut entries = self.lookup_command_var(id.name.as_str());
            if !entries.is_empty() {
                // Batch response checks and scan bans are independent of
                // input. Batch size still needs an unresolved-input report.
                let mut unresolved = false;
                entries.retain_mut(|(kind, input)| {
                    *input = None;
                    match kind {
                        CommandKind::Item(DynamoOpKind::Scan | DynamoOpKind::PaginateScan) => true,
                        CommandKind::Item(op) => {
                            unresolved = true;
                            matches!(
                                op,
                                DynamoOpKind::BatchGetItem | DynamoOpKind::BatchWriteItem
                            )
                        }
                        _ => true,
                    }
                });
                if unresolved {
                    entries.push((CommandKind::Item(DynamoOpKind::Unknown), None));
                }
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
