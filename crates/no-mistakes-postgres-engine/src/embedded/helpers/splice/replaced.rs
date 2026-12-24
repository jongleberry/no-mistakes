//! Holes whose text takes the place of the fragment literal before them.

use super::RecoveredSql;
use crate::embedded::placeholders::{count_placeholders, renumber_placeholders, Counts};
use crate::fx::FxHashMap;
use std::ops::Range;

/// The fragment literals written before a hole whose text replaces them, by
/// site index (see [`ImportedSite::base`](crate::embedded::helpers::ImportedSite::base)).
pub type Replaced = FxHashMap<usize, String>;

/// Widens the marker of each hole in `replaced` over the literal before it.
/// `None` when that exact text is not there.
pub(super) fn cover(
    caller: &RecoveredSql,
    markers: &mut [(Range<usize>, usize)],
    replaced: &Replaced,
) -> Option<()> {
    for (range, site) in markers {
        let Some(literal) = replaced.get(site) else {
            continue;
        };
        let before = &caller.sql[..range.start];
        let (total, own) = (count_placeholders(before), count_placeholders(literal));
        let offset = Counts {
            all: total.all.checked_sub(own.all)?,
            binds: total.binds.checked_sub(own.binds)?,
        };
        range.start = before
            .strip_suffix(renumber_placeholders(literal, offset).as_str())?
            .len();
    }
    Some(())
}
