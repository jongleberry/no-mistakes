use super::RULE_ID;
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::baseline::{
    validate_baseline_file, BaselineEntry, BaselineFile, BaselineIndex, InvalidBaseline,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Document {
    version: u32,
    #[serde(default)]
    entries: Vec<BaselineEntry>,
    #[serde(default)]
    file_totals: Vec<FileTotal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileTotal {
    file: String,
    max: u32,
    reason: Option<String>,
}

/// File totals have their own key space because any string can name a JS method.
pub struct ComplexityBaseline {
    pub functions: BaselineFile,
    pub totals: BaselineIndex,
    /// The rows of `totals` in file order.
    pub total_rows: Vec<BaselineEntry>,
}

pub fn parse_complexity_baseline(raw: &str) -> Result<ComplexityBaseline> {
    let doc: Document = serde_json::from_str(raw).context(InvalidBaseline)?;
    let functions = BaselineFile {
        version: doc.version,
        entries: doc.entries,
    };
    validate_baseline_file(RULE_ID, &functions).context(InvalidBaseline)?;
    let files = BaselineFile {
        version: doc.version,
        entries: doc
            .file_totals
            .into_iter()
            .map(|entry| BaselineEntry {
                file: entry.file,
                symbol: super::total::FILE_SYMBOL.into(),
                max: entry.max,
                reason: entry.reason,
            })
            .collect(),
    };
    let totals = BaselineIndex::build(RULE_ID, Some(&files), &[]).context(InvalidBaseline)?;
    Ok(ComplexityBaseline {
        functions,
        totals,
        total_rows: files.entries,
    })
}
