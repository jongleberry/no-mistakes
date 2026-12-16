use super::{relation_suffix_key, BTreeMap, Presence, SqlParentLinks};
use crate::idents::relation_part_key;

type Namesakes = BTreeMap<String, std::collections::BTreeSet<String>>;

// State snapshots restore this index with presence on rollback. Keep absent
// destinations indexed because a bare rename can revive them as candidates.
pub(super) fn index(names: &mut Namesakes, key: &str) {
    let suffix = relation_suffix_key(key);
    if suffix != key {
        names
            .entry(suffix.to_owned())
            .or_default()
            .insert(key.to_owned());
    }
}

pub(super) fn candidates(
    names: &Namesakes,
    presence: &mut BTreeMap<String, Presence>,
    old: &str,
    new: &str,
    path: &[String],
) {
    // A bare source may bind a qualified recreation on the default path.
    // Capture candidates at ALTER time, before later DDL can change them.
    if relation_suffix_key(old) == old {
        let candidates: Vec<_> = names
            .get(old)
            .into_iter()
            .flatten()
            .filter(|key| presence.get(*key) != Some(&Presence::Absent))
            .filter(|key| {
                path.is_empty()
                    || relation_key(key)
                        .1
                        .is_some_and(|schema| path.contains(&schema))
            })
            .map(|key| destination(key, new.to_owned()))
            .collect();
        for candidate in candidates {
            if presence.get(&candidate) == Some(&Presence::Absent) {
                presence.insert(candidate, Presence::RenameCandidate);
            }
        }
    }
}

pub(super) fn rename(
    parents: &mut BTreeMap<String, SqlParentLinks>,
    old: &str,
    new: &str,
    history_len: usize,
) {
    if let Some(links) = parents.remove(old) {
        parents.insert(new.to_owned(), links);
    }
    for links in parents.values_mut() {
        for edge in &mut links.edges {
            if edge.parent == old {
                edge.original_parent.get_or_insert_with(|| old.to_owned());
                edge.parent_renames.push(history_len);
                edge.parent = new.to_owned();
            }
        }
    }
}

fn relation_key(name: &str) -> (String, Option<String>) {
    let mut parts = crate::decoded_parts(name).into_iter().rev();
    (parts.next().unwrap_or_default(), parts.next())
}

pub(super) fn destination(old: &str, new: String) -> String {
    match relation_key(old).1 {
        Some(schema) => format!("{}.{}", relation_part_key(&schema), new),
        None => new,
    }
}
