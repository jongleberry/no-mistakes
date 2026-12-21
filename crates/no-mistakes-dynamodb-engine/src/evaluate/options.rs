use crate::facts::DynamoLanguage;
use crate::schema::DynamoSchema;
use anyhow::Result;
use globset::{Glob, GlobMatcher};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use serde::Deserialize;

/// Scoped administrative exception allowing a DynamoDB `Scan`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamoScanAllowEntry {
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub glob: Option<String>,
    #[serde(default)]
    pub table: Option<String>,
    pub reason: String,
}

/// Tenant key enforcement configuration for DynamoDB items.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamoTenantKeyPolicy {
    pub attribute: String,
    #[serde(default)]
    pub required_prefix: Option<String>,
    #[serde(default)]
    pub tables: Vec<String>,
    #[serde(default)]
    pub exclude_tables: Vec<String>,
}

/// TTL attribute enforcement configuration for DynamoDB writes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamoTtlPolicy {
    pub attribute: String,
    #[serde(default)]
    pub tables: Vec<String>,
    #[serde(default)]
    pub exclude_tables: Vec<String>,
}

/// Routing policy for warning-level DynamoDB diagnostics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DynamoWarningPolicy {
    #[default]
    Advise,
    Report,
    Ignore,
}

/// Configuration options for the `dynamodb-access-safety` check rule.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DynamodbAccessSafetyOptions {
    pub schema_path: Option<String>,
    pub schema: Option<DynamoSchema>,
    pub languages: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub allow_scans: Vec<DynamoScanAllowEntry>,
    pub tenant_key: Option<DynamoTenantKeyPolicy>,
    pub ttl: Option<DynamoTtlPolicy>,
    pub warnings: DynamoWarningPolicy,
    pub max_batch_get_items: usize,
    pub max_batch_write_items: usize,
    pub max_transact_items: usize,
    pub hot_key_literals: Vec<String>,
    pub custom_wrappers: Vec<String>,
    pub unanalyzable: Option<Unanalyzable>,
}

impl Default for DynamodbAccessSafetyOptions {
    fn default() -> Self {
        Self {
            schema_path: None,
            schema: None,
            languages: vec!["rust".to_owned(), "typescript".to_owned()],
            include: Vec::new(),
            exclude: Vec::new(),
            allow_scans: Vec::new(),
            tenant_key: None,
            ttl: None,
            warnings: DynamoWarningPolicy::Advise,
            max_batch_get_items: 100,
            max_batch_write_items: 25,
            max_transact_items: 100,
            hot_key_literals: Vec::new(),
            custom_wrappers: Vec::new(),
            unanalyzable: None,
        }
    }
}

impl DynamodbAccessSafetyOptions {
    pub fn validate(&self) -> Result<()> {
        for lang in &self.languages {
            anyhow::ensure!(
                matches!(
                    lang.as_str(),
                    "rust" | "typescript" | "go" | "python" | "csharp" | "swift"
                ),
                "unknown DynamoDB analysis language `{lang}`; expected `rust`, `csharp`, `swift`, `go`, `python` or `typescript`"
            );
        }
        anyhow::ensure!(
            self.max_batch_get_items > 0,
            "maxBatchGetItems must be greater than zero"
        );
        anyhow::ensure!(
            self.max_batch_write_items > 0,
            "maxBatchWriteItems must be greater than zero"
        );
        anyhow::ensure!(
            self.max_transact_items > 0,
            "maxTransactItems must be greater than zero"
        );
        for entry in &self.allow_scans {
            anyhow::ensure!(
                !entry.reason.trim().is_empty(),
                "allowScans entries require a non-empty `reason`"
            );
            anyhow::ensure!(
                entry.file.is_some() || entry.glob.is_some() || entry.table.is_some(),
                "allowScans entry with reason `{}` must scope at least one of `file`, `glob`, or `table`",
                entry.reason
            );
            if let Some(glob) = &entry.glob {
                Glob::new(glob)?;
            }
        }
        if let Some(tk) = &self.tenant_key {
            anyhow::ensure!(
                !tk.attribute.trim().is_empty(),
                "tenantKey.attribute must not be empty"
            );
        }
        if let Some(ttl) = &self.ttl {
            anyhow::ensure!(
                !ttl.attribute.trim().is_empty(),
                "ttl.attribute must not be empty"
            );
        }
        Ok(())
    }

    pub fn allows_language(&self, lang: DynamoLanguage) -> bool {
        let name = match lang {
            DynamoLanguage::CSharp => "csharp",
            DynamoLanguage::Swift => "swift",
            DynamoLanguage::Go => "go",
            DynamoLanguage::Python => "python",
            DynamoLanguage::Rust => "rust",
            DynamoLanguage::TypeScript => "typescript",
        };
        self.languages.iter().any(|l| l == name)
    }

    pub fn compile_allow_globs(&self) -> Result<Vec<Option<GlobMatcher>>> {
        self.allow_scans
            .iter()
            .map(|entry| {
                entry
                    .glob
                    .as_deref()
                    .map(|g| Ok(Glob::new(g)?.compile_matcher()))
                    .transpose()
            })
            .collect()
    }
}

pub(super) fn table_covered(table: &str, tables: &[String], exclude: &[String]) -> bool {
    if exclude.iter().any(|t| t == table) {
        return false;
    }
    tables.is_empty() || tables.iter().any(|t| t == table)
}
