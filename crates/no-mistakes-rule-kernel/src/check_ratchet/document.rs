use super::BaselineDocument;
use crate::baseline::relative_baseline_path;
use anyhow::{ensure, Result};
use std::collections::BTreeSet;

pub(super) const VERSION: u32 = 1;

pub fn validate(doc: &BaselineDocument) -> Result<()> {
    ensure!(
        doc.version == VERSION,
        "unsupported check baseline version {}",
        doc.version
    );
    let mut keys = BTreeSet::new();
    let mut count_totals = std::collections::BTreeMap::<&str, usize>::new();
    for entry in &doc.entries {
        let normalized = relative_baseline_path("baselineRatchet", "entry file", &entry.file)?;
        ensure!(
            normalized.to_string_lossy().replace('\\', "/") == entry.file,
            "check baseline entry file must be normalized"
        );
        ensure!(
            matches!(entry.kind.as_str(), "unanalyzable" | "unproven-query")
                || entry
                    .kind
                    .strip_prefix("advisory:")
                    .is_some_and(|rule| !rule.trim().is_empty()),
            "unknown check baseline kind `{}`",
            entry.kind
        );
        ensure!(
            entry.fingerprint.len() == 32
                && entry
                    .fingerprint
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
            "invalid check baseline fingerprint for `{}`",
            entry.file
        );
        ensure!(
            entry.count > 0,
            "check baseline count must be positive for `{}`",
            entry.file
        );
        let total = count_totals.entry(entry.kind.as_str()).or_default();
        ensure!(
            *total <= usize::MAX - entry.count,
            "check baseline count total overflows for kind `{}`",
            entry.kind
        );
        *total += entry.count;
        ensure!(
            keys.insert((
                &entry.kind,
                &entry.file,
                &entry.fingerprint,
                &entry.analysis_profiles,
            )),
            "duplicate check baseline entry for `{}`",
            entry.file
        );
    }
    Ok(())
}

pub fn fingerprint(parts: impl IntoIterator<Item = impl AsRef<str>>) -> String {
    fingerprint_parts(parts, |part| part.as_ref().as_bytes())
}

pub fn fingerprint_bytes(parts: impl IntoIterator<Item = impl AsRef<[u8]>>) -> String {
    fingerprint_parts(parts, AsRef::as_ref)
}

fn fingerprint_parts<T>(parts: impl IntoIterator<Item = T>, bytes: impl Fn(&T) -> &[u8]) -> String {
    const OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    let mut hash = OFFSET;
    for part in parts {
        let part = bytes(&part);
        for byte in (part.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(part.iter().copied())
        {
            hash = (hash ^ u128::from(byte)).wrapping_mul(PRIME);
        }
    }
    format!("{hash:032x}")
}
