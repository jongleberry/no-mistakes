use super::RULE_ID;
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::baseline::{
    BaselineEntry, BaselineFile, BaselineIndex, InvalidBaseline,
};
use serde::Deserialize;

/// A crap baseline entry: the shared fields plus an optional complexity ceiling.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CrapBaselineEntry {
    file: String,
    symbol: String,
    max: u32,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    max_complexity: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CrapBaselineDoc {
    version: u32,
    #[serde(default)]
    entries: Vec<CrapBaselineEntry>,
}

/// A parsed crap baseline file: the shared baseline plus per-function complexity ceilings.
pub struct CrapBaseline {
    pub file: BaselineFile,
    pub ceilings: BaselineIndex,
}

/// Parses a crap baseline file. `maxComplexity` on an entry is a complexity ceiling that
/// holds whatever the function's coverage or CRAP `max`.
pub fn parse_crap_baseline_json(raw: &str) -> Result<CrapBaseline> {
    let doc: CrapBaselineDoc = serde_json::from_str(raw).context(InvalidBaseline)?;
    let ceilings = BaselineFile {
        version: doc.version,
        entries: doc
            .entries
            .iter()
            .filter_map(|entry| {
                entry.max_complexity.map(|max| BaselineEntry {
                    file: entry.file.clone(),
                    symbol: entry.symbol.clone(),
                    max,
                    reason: None,
                })
            })
            .collect(),
    };
    let file = BaselineFile {
        version: doc.version,
        entries: doc
            .entries
            .into_iter()
            .map(|entry| BaselineEntry {
                file: entry.file,
                symbol: entry.symbol,
                max: entry.max,
                reason: entry.reason,
            })
            .collect(),
    };
    let build = || {
        BaselineIndex::build(RULE_ID, Some(&file), &[])?;
        BaselineIndex::build(RULE_ID, Some(&ceilings), &[])
    };
    let ceilings = build().context(InvalidBaseline)?;
    Ok(CrapBaseline { file, ceilings })
}
