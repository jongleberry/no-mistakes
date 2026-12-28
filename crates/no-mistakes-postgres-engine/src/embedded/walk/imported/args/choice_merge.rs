//! Keeping an explicit runtime choice between two fragment-carrying values.

use super::holder_arms::merge_arms;
use crate::embedded::helpers::dag::Container;
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;

/// The most nodes an arm scan visits before the record keeps the merged
/// approximation. Exact correlation is a bounded-precision representation:
/// the scan stays proportional to the forms expansion it enables, and larger
/// records use the same cautious merge as other unproven shapes.
const CHOICE_SCAN_NODES: usize = crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;

/// Merge two possible values without losing a provable either/or between SQL
/// fragments. The whole arms stay one choice, so properties cannot combine
/// across arms that runtime never chooses together. Only arms that both may
/// carry SQL use this representation; a plain or uncertain arm keeps the
/// prior shared-shape merge rather than changing mixed-shape policy here.
pub(super) fn merge_sql_choice(then: SiteArg, otherwise: SiteArg) -> SiteArg {
    let then_sql = scan_choice_arm(&then);
    let otherwise_sql = scan_choice_arm(&otherwise);
    if then_sql == Some(true) && otherwise_sql == Some(true) && then != otherwise {
        return SiteArg::Choice(vec![then, otherwise].into());
    }
    merge_arms(then, otherwise)
}

/// Scan one bounded arm for the two facts the representation needs: it may
/// carry SQL, and every reader can keep the whole-arm choice. `Some(bool)`
/// answers the first when the second holds; `None` covers an unsafe shape or
/// one larger than the scan budget. Shared containers scan once; the hard
/// budget is what bounds the scan, so a repeated reference cannot multiply it
/// into unbounded tree work even before the forms expansion runs.
fn scan_choice_arm(arg: &SiteArg) -> Option<bool> {
    let mut remaining = CHOICE_SCAN_NODES;
    let mut seen = crate::fx::FxHashSet::default();
    scan(arg, &mut remaining, &mut seen)
}

fn scan(
    arg: &SiteArg,
    remaining: &mut usize,
    seen: &mut crate::fx::FxHashSet<crate::embedded::helpers::dag::Node>,
) -> Option<bool> {
    if let Some(node) = arg.node() {
        if seen.contains(&node) {
            return Some(false);
        }
        seen.insert(node);
    }
    if *remaining == 0 {
        return None;
    }
    *remaining -= 1;
    match arg {
        SiteArg::Fragment(_) | SiteArg::Imported(_) => Some(true),
        SiteArg::Object(props) => {
            let mut keys = crate::fx::FxHashSet::default();
            let mut sql = false;
            for (key, value) in props.iter() {
                if key == SPREAD || !keys.insert(key.as_str()) {
                    return None;
                }
                sql |= scan(value, remaining, seen)?;
            }
            Some(sql)
        }
        SiteArg::Array(items) | SiteArg::Choice(items) => {
            let mut sql = false;
            for item in items.iter() {
                sql |= scan(item, remaining, seen)?;
            }
            Some(sql)
        }
        SiteArg::OpenObject(_)
        | SiteArg::AfterRead(_)
        | SiteArg::WrittenImports(_)
        | SiteArg::ImportedCall(_) => None,
        _ => Some(false),
    }
}

#[cfg(test)]
mod tests;
