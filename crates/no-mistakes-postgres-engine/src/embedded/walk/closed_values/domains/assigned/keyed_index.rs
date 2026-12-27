//! The sharing answers for one inline object literal, built once: every
//! destructured position's keyed lookup reuses the direct index and the
//! positional override lists instead of rescanning the property vector
//! per binding.

use super::shares::collect_shared;
use crate::fx::FxHashMap;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind as Property};
use std::collections::HashSet;

/// Keyed source answers for one object literal: the last direct property
/// of each key indexed with its value's sources, and each position's own
/// spread or unresolved-computed sources — a computed key the analysis
/// cannot read may supply or overwrite exactly as a spread does. The
/// union a binding needs is materialized per query rather than per
/// position, so building stays linear in the literal's sources even when
/// few positions are ever destructured.
pub(super) struct KeyedIndex {
    direct: FxHashMap<String, (usize, Vec<String>)>,
    /// Only positions that actually carry spread or unresolved-computed
    /// sources, in increasing order: keyed lookups binary-seek into the
    /// relevant suffix instead of walking every empty position after
    /// their direct property.
    overrides: Vec<(usize, Vec<String>)>,
}

impl KeyedIndex {
    pub(super) fn build(object: &ObjectExpression<'_>) -> Self {
        let mut direct: FxHashMap<String, (usize, Vec<String>)> = FxHashMap::default();
        let mut overrides: Vec<(usize, Vec<String>)> = Vec::new();
        for (pos, candidate) in object.properties.iter().enumerate() {
            let mut override_sources = Vec::new();
            match candidate {
                Property::ObjectProperty(property) => {
                    match no_mistakes_ts_facts::ast::property_key_name(&property.key) {
                        Some(key) => {
                            let mut shared = Vec::new();
                            collect_shared(&property.value, &mut shared);
                            direct.insert(key.into_owned(), (pos, shared));
                        }
                        None => collect_shared(&property.value, &mut override_sources),
                    }
                }
                Property::SpreadProperty(spread) => {
                    collect_shared(&spread.argument, &mut override_sources);
                }
                Property::MethodProperty(_) => {}
            }
            if !override_sources.is_empty() {
                overrides.push((pos, override_sources));
            }
        }
        Self { direct, overrides }
    }

    /// Everything a keyed position may hold: the last direct property's
    /// sources joined by whatever a spread or computed key after it may
    /// override with — every one of them when no direct property exists.
    pub(super) fn sources(&self, key: &str) -> Vec<String> {
        let mut shared: Vec<String> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        let after = match self.direct.get(key) {
            Some((pos, direct)) => {
                for source in direct {
                    if seen.insert(source.as_str()) {
                        shared.push(source.clone());
                    }
                }
                pos + 1
            }
            None => 0,
        };
        let start = self.overrides.partition_point(|(pos, _)| *pos < after);
        for (_, sources) in &self.overrides[start..] {
            for source in sources {
                if seen.insert(source.as_str()) {
                    shared.push(source.clone());
                }
            }
        }
        shared
    }
}
