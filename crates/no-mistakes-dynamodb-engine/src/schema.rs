use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Declared DynamoDB schema for tables, indexes, TTL, and tenant keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamoSchema {
    pub tables: BTreeMap<String, DynamoTableSchema>,
}

/// Declared schema for one DynamoDB table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamoTableSchema {
    pub partition_key: String,
    #[serde(default)]
    pub sort_key: Option<String>,
    #[serde(default)]
    pub gsis: BTreeMap<String, DynamoIndexSchema>,
    #[serde(default)]
    pub lsis: BTreeMap<String, DynamoIndexSchema>,
    #[serde(default)]
    pub ttl_attribute: Option<String>,
    #[serde(default)]
    pub tenant_key_attribute: Option<String>,
}

/// Key schema for a global or local secondary index.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamoIndexSchema {
    pub partition_key: String,
    #[serde(default)]
    pub sort_key: Option<String>,
}

/// Kind of declared DynamoDB secondary index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamoIndexKind {
    Gsi,
    Lsi,
}

impl DynamoSchema {
    /// Parse a JSON or YAML schema document.
    pub fn parse_str(path: &Path, content: &str) -> Result<Self> {
        let is_json = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("json"));
        let schema: Self = if is_json {
            serde_json::from_str(content)
                .with_context(|| format!("parse DynamoDB schema JSON {}", path.display()))?
        } else {
            serde_yaml::from_str(content)
                .with_context(|| format!("parse DynamoDB schema YAML {}", path.display()))?
        };
        schema.validate(path)?;
        Ok(schema)
    }

    fn validate(&self, path: &Path) -> Result<()> {
        for (table_name, table) in &self.tables {
            anyhow::ensure!(
                !table.partition_key.trim().is_empty(),
                "{}: table `{table_name}` requires a non-empty partitionKey",
                path.display()
            );
            for (index_name, gsi) in &table.gsis {
                anyhow::ensure!(
                    !gsi.partition_key.trim().is_empty(),
                    "{}: GSI `{index_name}` on `{table_name}` requires a non-empty partitionKey",
                    path.display()
                );
            }
            for (index_name, lsi) in &table.lsis {
                anyhow::ensure!(
                    !lsi.partition_key.trim().is_empty(),
                    "{}: LSI `{index_name}` on `{table_name}` requires a non-empty partitionKey",
                    path.display()
                );
            }
        }
        Ok(())
    }

    /// Look up a secondary index on a declared table.
    pub fn resolve_index(
        &self,
        table: &str,
        index_name: &str,
    ) -> Option<(DynamoIndexKind, &DynamoIndexSchema)> {
        let table = self.tables.get(table)?;
        if let Some(gsi) = table.gsis.get(index_name) {
            return Some((DynamoIndexKind::Gsi, gsi));
        }
        table
            .lsis
            .get(index_name)
            .map(|lsi| (DynamoIndexKind::Lsi, lsi))
    }

    /// Resolve the `(partition_key, sort_key)` pair for a table or declared index.
    pub fn resolve_key_pair<'a>(
        &'a self,
        table_name: &str,
        index_name: Option<&str>,
    ) -> Option<(&'a str, Option<&'a str>)> {
        let table = self.tables.get(table_name)?;
        match index_name {
            Some(index) => self
                .resolve_index(table_name, index)
                .map(|(_, idx)| (idx.partition_key.as_str(), idx.sort_key.as_deref())),
            None => Some((table.partition_key.as_str(), table.sort_key.as_deref())),
        }
    }
}
