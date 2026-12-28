//! Go declarations. A new variable hides an outer one with the same name.
use super::state::{ParamKey, State};
use super::summary_state::SummaryState;
use super::{pool_target::PoolTarget, BindingKind};
use std::collections::BTreeMap;

pub(super) fn eval_hide(binding: &str, outer: Option<&str>, keeps_pools: bool, st: &mut State) {
    let inherits = outer.filter(|_| st.imports_driver);
    let mut pools = renamed(&st.pools, inherits, binding);
    // A connection is no pool either, so a call on the variable that hides it stays quiet.
    let non_pools = st.non_pools.keys().chain(st.handles.keys());
    let non_pools: Vec<_> = non_pools
        .filter_map(|name| Some(format!("{binding}{}", part_of(name, outer?)?)))
        .collect();
    if !keeps_pools {
        let unproven = |(name, pool): (String, PoolTarget)| (name, pool.unproven());
        pools = pools.into_iter().map(unproven).collect();
    }
    st.clear_binding(binding);
    st.pools.retain(|name, _| !is_field(name, binding));
    st.non_pools.retain(|name, _| !is_field(name, binding));
    st.pools.extend(pools);
    st.non_pools.extend(
        non_pools
            .into_iter()
            .map(|name| (name, BindingKind::NonPool)),
    );
}

pub(super) fn eval_declare(binding: &str, source: &str, st: &mut State) {
    let pools = fields(&st.pools, source, binding);
    let non_pools = fields(&st.non_pools, source, binding);
    if pools.is_empty() && non_pools.is_empty() {
        return;
    }
    st.pools.retain(|name, _| !is_field(name, binding));
    st.non_pools.retain(|name, _| !is_field(name, binding));
    st.pools.extend(pools);
    st.non_pools.extend(non_pools);
}

pub(super) fn summarize_hide(
    binding: &str,
    outer: Option<&str>,
    keeps_pools: bool,
    st: &mut SummaryState,
) {
    let inherits = outer.filter(|_| st.imports_driver);
    let mut aliases = renamed(&st.aliases, inherits, binding);
    if !keeps_pools {
        for (_, keys) in &mut aliases {
            *keys = keys.iter().map(ParamKey::unproven).collect();
        }
    }
    st.clear_binding(binding);
    st.aliases.retain(|name, _| !is_field(name, binding));
    st.aliases.extend(aliases);
}

pub(super) fn summarize_declare(binding: &str, source: &str, st: &mut SummaryState) {
    let aliases = fields(&st.aliases, source, binding);
    if !aliases.is_empty() {
        st.aliases.retain(|name, _| !is_field(name, binding));
        st.aliases.extend(aliases);
    }
}

/// What is known of `outer` and its fields, under the name `binding`.
fn renamed<V: Clone>(
    known: &BTreeMap<String, V>,
    outer: Option<&str>,
    binding: &str,
) -> Vec<(String, V)> {
    let entries = known.iter().filter_map(|(name, value)| {
        let part = part_of(name, outer?)?;
        Some((format!("{binding}{part}"), value.clone()))
    });
    entries.collect()
}

fn fields<V: Clone>(known: &BTreeMap<String, V>, source: &str, binding: &str) -> Vec<(String, V)> {
    let mut entries = renamed(known, Some(source), binding);
    entries.retain(|(name, _)| name != binding);
    entries
}

fn is_field(name: &str, variable: &str) -> bool {
    part_of(name, variable).is_some_and(|part| !part.is_empty())
}

/// The rest of `name` after `variable`: empty for the variable itself, or a path of fields.
fn part_of<'a>(name: &'a str, variable: &str) -> Option<&'a str> {
    let part = name.strip_prefix(variable)?;
    (part.is_empty() || part.starts_with('.')).then_some(part)
}

/// Retain a receiver across paths, but require agreement to trust its Begin result.
pub(super) fn join_non_pools(
    left: &mut BTreeMap<String, BindingKind>,
    right: &BTreeMap<String, BindingKind>,
) {
    left.retain(|name, result| {
        let Some(other) = right.get(name) else {
            return false;
        };
        if result != other {
            *result = BindingKind::Unknown;
        }
        true
    });
}
