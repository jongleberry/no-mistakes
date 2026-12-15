//! Necessary-substring scans used before per-line regexes.
//!
//! A miss means the regex cannot match. A hit is not a finding.

use memchr::memmem;

pub(crate) fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    memmem::Finder::new(needle).find(haystack).is_some()
}

pub(crate) fn contains_hex_run(haystack: &[u8], min_len: usize) -> bool {
    let mut run = 0usize;
    for &byte in haystack {
        if byte.is_ascii_hexdigit() {
            run += 1;
            if run >= min_len {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
