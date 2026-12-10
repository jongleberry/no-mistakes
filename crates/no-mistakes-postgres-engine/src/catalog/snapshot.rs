use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Snapshot {
    /// Stated by the generator, never assumed: a missing value is a load error.
    pub(super) coverage: super::CatalogCoverage,
    #[serde(skip)]
    pub(super) relation_coverage: Option<super::CatalogCoverage>,
    #[serde(skip)]
    pub(super) column_allowances_proven: bool,
    #[serde(default)]
    pub(super) schema: Option<String>,
    /// Only explicitly requested schemas are authoritative; a missing key is unknown.
    #[serde(default)]
    pub(super) search_path_evidence: BTreeMap<String, Option<BTreeSet<String>>>,
    /// Connection identity stated by the producer; older catalogs leave it unknown.
    #[serde(default)]
    pub(super) current_database: Option<String>,
    #[serde(default)]
    pub(super) tables: BTreeMap<String, SnapshotTable>,
    #[serde(default)]
    pub(super) functions: BTreeMap<String, SnapshotFunction>,
    #[serde(default)]
    pub(super) enums: BTreeMap<String, SnapshotEnum>,
    #[serde(default)]
    pub(super) views: BTreeMap<String, SnapshotView>,
}

impl Snapshot {
    pub(super) fn set_projected_coverage(&mut self, coverage: super::CatalogCoverage) {
        self.coverage = coverage;
        self.relation_coverage = None;
        self.column_allowances_proven = false;
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotTable {
    pub(super) row_security: Option<super::CatalogRowSecurity>,
    pub(super) relation_kind: String,
    /// Optional parent identity for hand-authored snapshots that retain partition leaves.
    pub(super) partition_of: Option<String>,
    pub(super) inherited_from: Vec<String>,
    pub(super) has_descendants: Option<bool>,
    pub(super) omitted_partition_leaves: Option<u32>,
    pub(super) comment: Option<String>,
    pub(super) columns: Option<BTreeMap<String, SnapshotColumn>>,
    pub(super) primary_key: Option<SnapshotPrimaryKey>,
    pub(super) foreign_keys: BTreeMap<String, SnapshotForeignKey>,
    pub(super) check_constraints: BTreeMap<String, SnapshotCheck>,
    pub(super) unique_constraints: BTreeMap<String, SnapshotKeyConstraint>,
    pub(super) indexes: BTreeMap<String, SnapshotIndex>,
    pub(super) triggers: BTreeMap<String, SnapshotTrigger>,
    pub(super) physical_partition: Option<SnapshotPartition>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SnapshotColumn {
    /// Required: a missing type must fail the load rather than become `""`.
    pub(super) data_type: String,
    #[serde(default)]
    pub(super) nullable: bool,
    #[serde(default)]
    pub(super) default_expression: Option<String>,
    #[serde(default)]
    pub(super) generated: Option<String>,
    #[serde(default)]
    pub(super) generated_expression: Option<String>,
    #[serde(default)]
    pub(super) identity: Option<String>,
    #[serde(default)]
    pub(super) comment: Option<String>,
    #[serde(default)]
    pub(super) ordinal_position: u32,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotPrimaryKey {
    pub(super) columns: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotForeignKey {
    pub(super) columns: Vec<String>,
    pub(super) referenced_table: String,
    pub(super) referenced_columns: Vec<String>,
    pub(super) on_delete: String,
    pub(super) on_update: String,
    pub(super) validated: bool,
    pub(super) deferrable: bool,
}

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotCheck {
    pub(super) definition: String,
    #[serde(default = "default_validated")]
    pub(super) validated: bool,
}

fn default_validated() -> bool {
    true
}

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotKeyConstraint {
    pub(super) columns: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotIndex {
    pub(super) immediate: Option<bool>,
    pub(super) live: Option<bool>,
    pub(super) access_method: String,
    pub(super) unique: bool,
    pub(super) primary: bool,
    pub(super) constraint_backed: bool,
    pub(super) attached_partition: Option<bool>,
    pub(super) valid: bool,
    pub(super) ready: bool,
    pub(super) keys: Vec<SnapshotIndexKey>,
    #[serde(rename = "includedColumns")]
    pub(super) include_columns: Vec<String>,
    pub(super) predicate: Option<String>,
    pub(super) definition: String,
    #[serde(skip)]
    pub(super) static_uniqueness: bool,
    #[serde(skip)]
    pub(super) state_unobserved: bool,
    #[serde(skip)]
    pub(super) migration_index_proof: bool,
}

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotIndexKey {
    pub(super) ordering_supported: Option<bool>,
    pub(super) column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) opclass: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) collation: Option<String>,
    pub(super) expression: String,
    pub(super) descending: bool,
    pub(super) nulls_first: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotTrigger {
    pub(super) definition: String,
    #[serde(skip)]
    pub(super) parsed: Option<super::trigger::ParsedTrigger>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotPartition {
    pub(super) key: String,
    pub(super) default_only: Option<bool>,
    pub(super) default_only_requires_leaf: bool,
    pub(super) default_only_direct_child: Option<bool>,
}

impl SnapshotPartition {
    pub(super) fn default_leaf_only(&self) -> Option<bool> {
        self.default_only
            .filter(|default_only| !default_only || self.default_only_requires_leaf)
    }

    pub(super) fn default_direct_only(&self) -> Option<bool> {
        self.default_only_direct_child.or_else(|| {
            self.default_only
                .filter(|only| *only || !self.default_only_requires_leaf)
        })
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotFunction {
    pub(super) definition: String,
    pub(super) returns_set: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotEnum {
    pub(super) values: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SnapshotView {
    pub(super) columns: Option<BTreeMap<String, super::CatalogViewColumn>>,
    pub(super) indexes: Option<BTreeMap<String, SnapshotIndex>>,
    pub(super) materialized: bool,
    pub(super) definition: String,
    pub(super) comment: Option<String>,
}
