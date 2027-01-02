use anyhow::{ensure, Result};
use no_mistakes_postgres_engine::lock_inventory::{baseline_site_identity, LockInventoryBaseline};
use std::collections::BTreeSet;

pub fn validate(baseline: &LockInventoryBaseline) -> Result<()> {
    let mut keys = BTreeSet::new();
    for site in &baseline.sites {
        ensure!(
            !site.file.is_empty() && !site.category.is_empty() && !site.key.is_empty(),
            "empty baseline site identity"
        );
        ensure!(
            keys.insert(baseline_site_identity(site)),
            "duplicate baseline site {} ({})",
            site.key,
            site.file
        );
    }
    let mut unanalyzed_keys = BTreeSet::new();
    let mut unanalyzed_fingerprints = BTreeSet::new();
    for entry in &baseline.unanalyzed {
        ensure!(
            !entry.file.is_empty() && !entry.reason.is_empty(),
            "empty baseline unanalyzed identity"
        );
        ensure!(
            entry.count > 0,
            "baseline unanalyzed count must be positive ({}, {})",
            entry.file,
            entry.reason
        );
        if let Some(key) = entry.key.as_deref() {
            ensure!(!key.is_empty(), "empty baseline unanalyzed identity");
            ensure!(
                entry.line.is_none(),
                "keyed baseline unanalyzed entry cannot specify a line ({}, {})",
                entry.file,
                key
            );
            ensure!(
                entry.count == 1,
                "keyed baseline unanalyzed count must be 1 ({}, {})",
                entry.file,
                key
            );
            ensure!(
                unanalyzed_fingerprints.insert((entry.file.as_str(), key)),
                "duplicate baseline unanalyzed entry {} ({})",
                entry.file,
                key
            );
        } else {
            ensure!(
                entry.line != Some(0),
                "baseline unanalyzed line must be positive"
            );
            ensure!(
                unanalyzed_keys.insert((entry.file.as_str(), entry.line, entry.reason.as_str())),
                "duplicate baseline unanalyzed entry {} ({})",
                entry.file,
                entry.reason
            );
        }
    }
    Ok(())
}
