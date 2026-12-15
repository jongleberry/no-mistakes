use super::{fingerprint, BaselineSite};
use std::collections::BTreeMap;

/// (file, pre-identity statement fingerprint) -> unique current view fingerprint.
#[derive(Default)]
pub(super) struct ViewAliases(BTreeMap<(String, String), Option<String>>);

impl ViewAliases {
    pub(super) fn record(&mut self, file: &str, statement: &str, current: &str) {
        self.0
            .entry((file.into(), fingerprint([statement])))
            .and_modify(|owner| {
                if owner.as_deref() != Some(current) {
                    *owner = None;
                }
            })
            .or_insert_with(|| Some(current.to_owned()));
    }

    // Wait for both visible and suppressed findings. A shared statement-only
    // allowance cannot tell us which of two distinct views it covered.
    pub(super) fn attach(&mut self, sites: &mut [BaselineSite]) {
        if self.0.is_empty() {
            return;
        }
        let aliases: BTreeMap<_, _> = std::mem::take(&mut self.0)
            .into_iter()
            .filter_map(|((file, old), current)| Some(((file, current?), old)))
            .collect();
        for site in sites
            .iter_mut()
            .filter(|s| s.kind == "advisory:postgres-table-shape")
        {
            if let Some(old) = aliases.get(&(site.file.clone(), site.fingerprint.clone())) {
                site.legacy_fingerprints.push(old.clone());
            }
        }
    }
}
