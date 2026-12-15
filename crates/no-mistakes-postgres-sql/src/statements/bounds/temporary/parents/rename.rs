use super::{destination, relation_suffix_key, BTreeMap, Presence, SqlParentLinks};

pub(super) fn rename(
    parents: &mut BTreeMap<String, SqlParentLinks>,
    presence: &mut BTreeMap<String, Presence>,
    old: &str,
    new: &str,
) {
    // A bare source may bind a qualified recreation on the default path.
    // Capture candidates at ALTER time, before later DDL can change them.
    if relation_suffix_key(old) == old {
        let candidates: Vec<_> = presence
            .iter()
            .filter(|(key, status)| relation_suffix_key(key) == old && **status != Presence::Absent)
            .map(|(key, _)| destination(key, new.to_owned()))
            .collect();
        for candidate in candidates {
            if presence.get(&candidate) == Some(&Presence::Absent) {
                presence.insert(candidate, Presence::Possible);
            }
        }
    }
    if let Some(links) = parents.remove(old) {
        parents.insert(new.to_owned(), links);
    }
    for links in parents.values_mut() {
        if let Some(attached) = links.edges.remove(old) {
            links.edges.insert(new.to_owned(), attached);
        }
    }
}
