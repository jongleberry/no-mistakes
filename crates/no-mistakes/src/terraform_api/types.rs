use serde::Serialize;

/// One resource/module/output that references a queried address.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceRefRow {
    /// The referencing block's address (e.g. `aws_lb.web`).
    pub address: String,
    /// The file containing the reference, relative to the repo root.
    pub file: String,
}

/// One output exported by a module.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleOutput {
    pub name: String,
    /// Addresses the output's `value` expression references.
    pub references: Vec<String>,
}

/// One place a module's output is consumed by a root/parent module.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutputConsumer {
    pub output: String,
    /// The consuming block's address.
    pub from: String,
    /// The consuming file, relative to the repo root.
    pub file: String,
}

/// Result of `infra outputs <module-dir>`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleOutputsResult {
    /// The queried module directory, relative to the repo root.
    pub module: String,
    pub exports: Vec<ModuleOutput>,
    pub consumers: Vec<OutputConsumer>,
    /// Configured Terraform files omitted by the source policy.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skipped_files: Vec<String>,
}

/// One test file covering a queried `.tf` file.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestForRow {
    pub test_file: String,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Rows<'a, T> {
    Plain(&'a [T]),
    Detailed {
        rows: &'a [T],
        skipped_files: Vec<String>,
    },
}

impl super::InfraReport {
    /// Return the configured Terraform paths that the source policy excluded.
    pub fn skipped_files(&self) -> Vec<String> {
        let mut files: Vec<_> = self
            .facts
            .skipped_files
            .iter()
            .map(|p| self.rel(p))
            .collect();
        files.sort();
        files.dedup();
        files
    }

    /// Keep the original array response unless the caller requests skip details.
    pub fn rows<'a, T: Serialize>(
        &self,
        rows: &'a [T],
        include_skipped: bool,
    ) -> impl Serialize + 'a {
        if include_skipped {
            Rows::Detailed {
                rows,
                skipped_files: self.skipped_files(),
            }
        } else {
            Rows::Plain(rows)
        }
    }
}
