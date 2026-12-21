use super::BaselineDocument;
use crate::baseline_file_io;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

const VERSION: u32 = 2;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Header {
    version: u32,
}

pub(super) fn parse(file: &str, raw: &str) -> Result<BaselineDocument> {
    if !file.ends_with(".jsonl") {
        return Ok(serde_json::from_str(raw)?);
    }
    ensure!(
        raw.trim_start().starts_with('{'),
        "expected a check baseline object"
    );
    let mut lines = raw.lines();
    let first = lines.next().unwrap_or_default();
    let Ok(header) = serde_json::from_str::<Header>(first) else {
        // A moved v1 document must keep its ceilings on the first refresh.
        return Ok(serde_json::from_str(raw)?);
    };
    ensure!(
        header.version == VERSION,
        "unsupported check baseline version {}",
        header.version
    );
    let mut entries = Vec::new();
    for (index, line) in lines.enumerate() {
        let number = index + 2;
        ensure!(
            line.trim_start().starts_with('{'),
            "expected check baseline entry object on line {number}"
        );
        entries.push(
            serde_json::from_str(line)
                .with_context(|| format!("invalid check baseline entry on line {number}"))?,
        );
    }
    Ok(BaselineDocument {
        version: 1,
        entries,
    })
}

pub(super) fn publish(
    root: &Path,
    file: &str,
    doc: &BaselineDocument,
    existing: bool,
) -> Result<Vec<u8>> {
    if !file.ends_with(".jsonl") {
        return baseline_file_io::publish(root, file, doc, existing);
    }
    let mut bytes = serde_json::to_vec(&Header { version: VERSION })?;
    bytes.push(b'\n');
    for entry in &doc.entries {
        serde_json::to_writer(&mut bytes, entry)?;
        bytes.push(b'\n');
    }
    baseline_file_io::publish_bytes(root, file, &bytes, existing)?;
    Ok(bytes)
}
