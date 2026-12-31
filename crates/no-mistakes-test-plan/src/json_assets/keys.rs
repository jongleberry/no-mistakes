use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq)]
pub(super) enum Origin {
    Ordinary,
    Record { wrapper: String, id: String },
    NestedRecord,
    Container(String),
}

impl Origin {
    pub(super) fn mapped(&self, spelling: &str) -> Self {
        match self {
            Self::Record { wrapper, id } if spelling != id => Self::Container(wrapper.clone()),
            Self::Container(_) => self.clone(),
            _ => Self::Ordinary,
        }
    }
}

pub(super) struct ChangedKey {
    pub(super) origin: Origin,
    pub(super) object_ids: Vec<String>,
    pub(super) name: String,
    pub(super) spellings: BTreeSet<String>,
    pub(super) added: bool,
}

pub(super) fn changed_keys(before: &str, after: &str, record_key: &str) -> Result<Vec<ChangedKey>> {
    let before: Value = serde_json::from_str(before).context("invalid JSON before the edit")?;
    let after: Value = serde_json::from_str(after).context("invalid JSON after the edit")?;
    let mut changed = Vec::new();
    compare(Some(&before), Some(&after), record_key, &[], &mut changed)?;
    Ok(changed)
}

fn compare(
    before: Option<&Value>,
    after: Option<&Value>,
    record_key: &str,
    path: &[&str],
    changed: &mut Vec<ChangedKey>,
) -> Result<()> {
    if before == after {
        return Ok(());
    }
    match (before, after) {
        (Some(Value::Object(_)), Some(Value::Object(_)) | None)
        | (None, Some(Value::Object(_))) => {
            let old = before.and_then(Value::as_object);
            let new = after.and_then(Value::as_object);
            let keys: BTreeSet<_> = old
                .into_iter()
                .chain(new)
                .flat_map(|map| map.keys())
                .collect();
            let previous_count = changed.len();
            for key in keys {
                let mut child = path.to_vec();
                child.push(key);
                compare(
                    old.and_then(|map| map.get(key)),
                    new.and_then(|map| map.get(key)),
                    record_key,
                    &child,
                    changed,
                )?;
            }
            if !path.is_empty() && previous_count == changed.len() {
                changed.push(object_key(path, before.is_none()));
            }
        }
        // Without the array, even a lookup for an unrelated ID can throw.
        (Some(Value::Array(_)), None) | (None, Some(Value::Array(_))) => {
            bail!("JSON array {:?} was added or removed", path.join("."))
        }
        _ if record_array(before) || record_array(after) => {
            let old = records(before, record_key)?;
            let new = records(after, record_key)?;
            let keys: BTreeSet<_> = old.keys().chain(new.keys()).copied().collect();
            for key in keys {
                if old.get(key) != new.get(key) {
                    let mut child = path.to_vec();
                    // Keep the ID as one component, even when it contains dots.
                    child.push(key);
                    let mut change = path_key(&child, !old.contains_key(key));
                    // Only a directly wrapped array can be proved record-only.
                    // Deeper paths may contain object IDs independent of the record.
                    if let [wrapper] = path {
                        change.origin = Origin::Record {
                            wrapper: (*wrapper).to_owned(),
                            id: key.to_owned(),
                        };
                    } else {
                        change.origin = Origin::NestedRecord;
                        change.object_ids = interior_ids(&child);
                    }
                    changed.push(change);
                }
            }
        }
        _ if path.is_empty() => bail!("JSON root does not contain identifiable keys"),
        _ => changed.push(object_key(path, before.is_none())),
    }
    Ok(())
}

fn object_key(path: &[&str], added: bool) -> ChangedKey {
    let mut key = path_key(path, added);
    // The first and last properties are already spellings. Keep interior
    // properties intact because a dot can be part of the ID itself.
    key.object_ids = interior_ids(path);
    key
}

fn interior_ids(path: &[&str]) -> Vec<String> {
    match path {
        [_, interior @ .., _] => interior.iter().map(|id| (*id).to_owned()).collect(),
        _ => Vec::new(),
    }
}

fn path_key(path: &[&str], added: bool) -> ChangedKey {
    let name = path.join(".");
    let spellings = (1..=path.len())
        .map(|depth| path[..depth].join("."))
        .chain(path.last().map(|key| (*key).to_string()))
        .collect();
    ChangedKey {
        origin: Origin::Ordinary,
        object_ids: Vec::new(),
        name,
        spellings,
        added,
    }
}

fn record_array(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_array)
        .is_some_and(|entries| entries.iter().any(Value::is_object))
}

fn records<'a>(value: Option<&'a Value>, field: &str) -> Result<BTreeMap<&'a str, &'a Value>> {
    let mut records = BTreeMap::new();
    if let Some(value) = value {
        let entries = value
            .as_array()
            .context("record array changed its JSON type")?;
        for entry in entries {
            let key = entry
                .get(field)
                .and_then(Value::as_str)
                .with_context(|| format!("JSON record is missing a string {field:?} field"))?;
            if records.insert(key, entry).is_some() {
                bail!("JSON record key {key:?} is duplicated");
            }
        }
    }
    Ok(records)
}
