use super::{destination, relation_suffix_key, BTreeMap, Presence, SqlParentLinks};

pub(super) fn candidates(
    presence: &mut BTreeMap<String, Presence>,
    old: &str,
    new: &str,
    path: &[String],
) {
    // A bare source may bind a qualified recreation on the default path.
    // Capture candidates at ALTER time, before later DDL can change them.
    if relation_suffix_key(old) == old {
        let candidates: Vec<_> = presence
            .iter()
            .filter(|(key, status)| relation_suffix_key(key) == old && **status != Presence::Absent)
            .filter(|(key, _)| {
                key.as_str() != old
                    && (path.is_empty()
                        || super::relation_key(key)
                            .1
                            .is_some_and(|schema| path.contains(&schema)))
            })
            .map(|(key, _)| destination(key, new.to_owned()))
            .collect();
        for candidate in candidates {
            if presence.get(&candidate) == Some(&Presence::Absent) {
                presence.insert(candidate, Presence::RenameCandidate);
            }
        }
    }
}

pub(super) fn rename(parents: &mut BTreeMap<String, SqlParentLinks>, old: &str, new: &str) {
    if let Some(links) = parents.remove(old) {
        parents.insert(new.to_owned(), links);
    }
    for links in parents.values_mut() {
        if let Some(attached) = links.edges.remove(old) {
            links.edges.insert(new.to_owned(), attached);
        }
    }
}
