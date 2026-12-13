use super::{LockInventoryBaseline, LockInventoryBaselineSite, LockInventoryBaselineUnanalyzed};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

const VERSION: u32 = 2;
const MIGRATION: &str = "expected a version 2 JSON Lines header. For an old catalog, set baselineFile to a fresh path, run `no-mistakes postgres lock-inventory --write-baseline`, review the result, then replace the original file and restore baselineFile";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Header {
    version: u32,
}

// Site and allowance records have disjoint required fields (category vs
// reason). Both reject unknown fields, including a second header.
#[derive(Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(untagged)]
enum Row {
    Site(LockInventoryBaselineSite),
    Allowance(LockInventoryBaselineUnanalyzed),
}

impl Row {
    fn key(&self) -> Option<&str> {
        match self {
            Self::Site(site) => Some(&site.key),
            Self::Allowance(gap) => gap.key.as_deref(),
        }
    }
}

fn parse_record<T: serde::de::DeserializeOwned>(line: &str) -> Result<T> {
    // Serde also accepts positional arrays for structs. Catalog fields must be named.
    ensure!(line.trim_start().starts_with('{'), "expected a JSON object");
    Ok(serde_json::from_str(line)?)
}

impl LockInventoryBaseline {
    pub fn from_json_lines(source: &str) -> Result<Self> {
        let mut lines = source.lines();
        let header: Header = parse_record(lines.next().unwrap_or_default()).context(MIGRATION)?;
        ensure!(
            header.version == VERSION,
            "unsupported version {}. {MIGRATION}",
            header.version
        );
        let mut baseline = Self::default();
        for (index, line) in lines.enumerate() {
            let row = parse_record(line)
                .with_context(|| format!("invalid lock inventory record on line {}", index + 2))?;
            match row {
                Row::Site(site) => baseline.sites.push(site),
                Row::Allowance(gap) => baseline.unanalyzed.push(gap),
            }
        }
        Ok(baseline)
    }

    pub fn into_json_lines(self) -> Result<Vec<u8>> {
        let mut rows: Vec<_> = self
            .sites
            .into_iter()
            .map(Row::Site)
            .chain(self.unanalyzed.into_iter().map(Row::Allowance))
            .collect();
        rows.sort_unstable_by(|a, b| a.key().cmp(&b.key()).then_with(|| a.cmp(b)));
        let mut bytes = serde_json::to_vec(&Header { version: VERSION })?;
        bytes.push(b'\n');
        for row in rows {
            serde_json::to_writer(&mut bytes, &row)?;
            bytes.push(b'\n');
        }
        Ok(bytes)
    }
}
