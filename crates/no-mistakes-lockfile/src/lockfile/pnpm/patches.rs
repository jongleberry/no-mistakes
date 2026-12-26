use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

type Patches<'a> = BTreeMap<&'a str, BTreeSet<&'a str>>;

// A package's own patch precedes any peer bindings. A patch nested inside
// a peer binding belongs to the peer, not the package carrying it.
fn patched_locator(key: &str) -> Option<(&str, &str)> {
    let (package, suffix) = key.split_once('(')?;
    let hash = suffix.strip_prefix("patch_hash=")?.split_once(')')?.0;
    Some((package, hash))
}

pub(super) fn snapshot_hashes(document: &Value) -> Patches<'_> {
    let mut hashes = Patches::new();
    if let Some(snapshots) = document.get("snapshots").and_then(Value::as_mapping) {
        for key in snapshots.keys().filter_map(Value::as_str) {
            if let Some((package, hash)) = patched_locator(key) {
                hashes.entry(package).or_default().insert(hash);
            }
        }
    }
    hashes
}

// Older schemas put the modifier directly on the package key. Preserve
// registry integrity so a simultaneous archive change is still visible.
pub(super) fn include_hashes(fingerprint: &mut String, key: &str, patches: &Patches<'_>) {
    let direct = patched_locator(key).map(|(_, hash)| hash);
    for hash in direct
        .into_iter()
        .chain(patches.get(key).into_iter().flatten().copied())
    {
        fingerprint.push_str("(patch_hash=");
        fingerprint.push_str(hash);
        fingerprint.push(')');
    }
}
