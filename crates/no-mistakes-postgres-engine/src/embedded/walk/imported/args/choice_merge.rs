//! Keeping an explicit runtime choice between two fragment-carrying values.

use super::holder_arms::merge_arms;
use crate::embedded::helpers::program::exec::ops::SPREAD;
use crate::embedded::helpers::SiteArg;

/// Merge two possible values without losing a provable either/or between SQL
/// fragments. The whole arms stay one choice, so properties cannot combine
/// across arms that runtime never chooses together. Only arms that both may
/// carry SQL use this representation; a plain or uncertain arm keeps the
/// prior shared-shape merge rather than changing mixed-shape policy here.
pub(super) fn merge_sql_choice(then: SiteArg, otherwise: SiteArg) -> SiteArg {
    if then != otherwise
        && carries_sql(&then)
        && carries_sql(&otherwise)
        && choice_safe(&then)
        && choice_safe(&otherwise)
    {
        return SiteArg::Choice(vec![then, otherwise].into());
    }
    merge_arms(then, otherwise)
}

fn carries_sql(arg: &SiteArg) -> bool {
    arg.holds_fragment() || arg.holds_imported()
}

/// Whether every reader can keep the whole-arm choice. Destructuring follows
/// a choice only when each arm writes one property, so repeated keys, spreads
/// and open objects keep the prior cautious merge rather than gain precision
/// through one reader and lose it through another.
fn choice_safe(arg: &SiteArg) -> bool {
    match arg {
        SiteArg::Object(props) => {
            let mut keys = crate::fx::FxHashSet::default();
            props
                .iter()
                .all(|(key, value)| key != SPREAD && keys.insert(key.clone()) && choice_safe(value))
        }
        SiteArg::OpenObject(_) => false,
        SiteArg::Array(items) | SiteArg::Choice(items) => items.iter().all(choice_safe),
        SiteArg::AfterRead(_) | SiteArg::WrittenImports(_) | SiteArg::ImportedCall(_) => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests;
