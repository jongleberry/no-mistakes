//! Go declarations. A new variable hides the fields of an outer one with the same name.
use super::state::State;
use super::summary_state::SummaryState;
use std::collections::BTreeMap;

pub(super) fn eval_declare(binding: &str, source: Option<&str>, st: &mut State) {
    replace_fields(&mut st.pools, binding, source);
    let names = std::mem::take(&mut st.non_pools);
    let mut non_pools = names.into_iter().map(|name| (name, ())).collect();
    replace_fields(&mut non_pools, binding, source);
    st.non_pools = non_pools.into_keys().collect();
}

pub(super) fn summarize_declare(binding: &str, source: Option<&str>, st: &mut SummaryState) {
    replace_fields(&mut st.aliases, binding, source);
}

/// Forgets what is known of `binding.field`, and takes over what is known of `source.field`.
fn replace_fields<V: Clone>(known: &mut BTreeMap<String, V>, binding: &str, source: Option<&str>) {
    let mut fields = Vec::new();
    if let Some(source) = source {
        fields.extend(known.iter().filter_map(|(name, value)| {
            let field = field_of(name, source)?;
            Some((format!("{binding}.{field}"), value.clone()))
        }));
    }
    known.retain(|name, _| field_of(name, binding).is_none());
    known.extend(fields);
}

fn field_of<'a>(name: &'a str, variable: &str) -> Option<&'a str> {
    name.strip_prefix(variable)?.strip_prefix('.')
}
