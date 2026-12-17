use no_mistakes_postgres_engine::embedded::EmbeddedSqlCall;
use no_mistakes_postgres_sql::{leading_query_annotation, SqlStatementFileFacts};
use std::collections::{BTreeMap, BTreeSet};

pub const ANNOTATION_CLAIMS_LOCK: &str = "annotation-claims-lock";
pub const ANNOTATION_CLAIMS_LOCK_MESSAGE: &str =
    "the query name claims a lock but the statement does not take one; rename the query or its annotation";

/// Minimal call-site metadata needed to detect single-query functions whose name claims a lock.
pub struct CallerSite<'a> {
    pub call_offset: u32,
    pub caller_name: &'a str,
    pub caller_offset: u32,
    pub direct: bool,
}

/// Returns true when `name` contains a word-bounded `lock` token (case-insensitive).
pub fn claims_lock_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    name.to_ascii_lowercase()
        .match_indices("lock")
        .any(|(start, _)| {
            let begins_word = start == 0
                || !bytes[start - 1].is_ascii_alphabetic()
                || (bytes[start].is_ascii_uppercase()
                    && (bytes[start - 1].is_ascii_lowercase()
                        || bytes.get(start + 1).is_some_and(u8::is_ascii_lowercase)));
            let ends_word = match bytes.get(start + 4) {
                None => true,
                Some(next) if !next.is_ascii_alphabetic() => true,
                Some(next) => {
                    next.is_ascii_uppercase()
                        && (bytes[start + 3].is_ascii_lowercase()
                            || bytes.get(start + 5).is_some_and(u8::is_ascii_lowercase))
                }
            };
            begins_word && ends_word
        })
}

/// The invoked method segment of a callee: direct executor calls record only the
/// method, while forwarded calls qualify it with the executor identity for
/// pairing (`client.query`); the receiver names the executor, not the claim.
fn callee_method(callee: &str) -> &str {
    callee.rsplit('.').next().unwrap_or(callee)
}

/// Returns execution-start offsets of SQL calls that are the sole direct query inside a
/// lock-named function when no nested callback in that function executes a lock.
pub fn single_query_lock_callers<'a>(
    call_sites: impl IntoIterator<Item = CallerSite<'a>>,
    embedded_calls: impl IntoIterator<Item = (u32, bool)>,
) -> BTreeSet<u32> {
    let callers: BTreeMap<u32, (u32, bool)> = call_sites
        .into_iter()
        .filter(|site| claims_lock_name(site.caller_name))
        .map(|site| (site.call_offset, (site.caller_offset, site.direct)))
        .collect();
    let mut direct_counts = BTreeMap::new();
    let mut locked_nested = BTreeSet::new();
    let mut direct_calls = Vec::new();
    for (offset, has_lock) in embedded_calls {
        let Some(&(owner, direct)) = callers.get(&offset) else {
            continue;
        };
        if direct {
            *direct_counts.entry(owner).or_insert(0usize) += 1;
            direct_calls.push((offset, owner));
        } else if has_lock {
            locked_nested.insert(owner);
        }
    }
    direct_calls
        .into_iter()
        .filter_map(|(offset, owner)| {
            (direct_counts[&owner] == 1 && !locked_nested.contains(&owner)).then_some(offset)
        })
        .collect()
}

/// Returns true when a resolved statement claims a lock by caller name, executor callee, or leading
/// query annotation while taking no executed row lock, table lock, or advisory lock.
pub fn statement_claims_stale_lock(
    call: &EmbeddedSqlCall,
    statement: &SqlStatementFileFacts,
    owner_claim: bool,
) -> bool {
    if statement.lock_writes.has_executed_lock {
        return false;
    }
    if call.lock_helper.is_some() {
        return owner_claim;
    }
    let sql = statement
        .variant_locations
        .as_ref()
        .and_then(|locations| call.variants.get(locations.variant_index))
        .map(|variant| variant.sql_text.as_str())
        .or(call.sql_text.as_deref());
    owner_claim
        || claims_lock_name(callee_method(&call.callee))
        || sql
            .and_then(leading_query_annotation)
            .is_some_and(claims_lock_name)
}

#[cfg(test)]
mod tests;
