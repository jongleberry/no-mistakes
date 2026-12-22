use std::collections::BTreeSet;

/// Call-target and type names seen in one non-TS file's syntax tree, collected
/// during the parse independently of receiver proof so proof can never lose them.
/// `reportUnmatchedExecutorNames` treats a configured factory or type name as used
/// when it appears in `call_targets` or `type_names` of any selected C# or Swift file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddedSqlSyntaxNames {
    pub call_targets: BTreeSet<String>,
    pub type_names: BTreeSet<String>,
}
