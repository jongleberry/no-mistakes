//! The sharing answers for one inline object literal, built once: every
//! destructured position's keyed lookup reuses the direct index and the
//! suffix overrides instead of rescanning the property vector per binding.

use super::shares::collect_shared;
use crate::fx::FxHashMap;
use oxc_ast::ast::{ObjectExpression, ObjectPropertyKind as Property};

/// Keyed source answers for one object literal: the last direct property
/// of each key indexed with its value's sources, and the union of spread
/// and unresolved-computed sources from each position on — a computed key
/// the analysis cannot read may supply or overwrite exactly as a spread
/// does. Building once keeps many bindings over many properties linear
/// rather than scanning the vector backward per key.
pub(super) struct KeyedIndex {
    direct: FxHashMap<String, (usize, Vec<String>)>,
    override_from: Vec<Vec<String>>,
}

impl KeyedIndex {
    pub(super) fn build(object: &ObjectExpression<'_>) -> Self {
        let len = object.properties.len();
        let mut direct: FxHashMap<String, (usize, Vec<String>)> = FxHashMap::default();
        let mut override_from: Vec<Vec<String>> = vec![Vec::new(); len + 1];
        for (pos, candidate) in object.properties.iter().enumerate() {
            if let Property::ObjectProperty(property) = candidate {
                if let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&property.key) {
                    let mut shared = Vec::new();
                    collect_shared(&property.value, &mut shared);
                    direct.insert(key.into_owned(), (pos, shared));
                }
            }
        }
        for pos in (0..len).rev() {
            let mut acc = override_from[pos + 1].clone();
            let candidate = &object.properties[pos];
            let sources = match candidate {
                Property::SpreadProperty(spread) => Some(&spread.argument),
                Property::ObjectProperty(property)
                    if no_mistakes_ts_facts::ast::property_key_name(&property.key).is_none() =>
                {
                    Some(&property.value)
                }
                _ => None,
            };
            if let Some(value) = sources {
                let mut shared = Vec::new();
                collect_shared(value, &mut shared);
                for source in shared {
                    if !acc.contains(&source) {
                        acc.push(source);
                    }
                }
            }
            override_from[pos] = acc;
        }
        Self {
            direct,
            override_from,
        }
    }

    /// Everything a keyed position may hold: the last direct property's
    /// sources joined by whatever a spread or computed key after it may
    /// override with — every one of them when no direct property exists.
    pub(super) fn sources(&self, key: &str) -> Vec<String> {
        let mut shared = Vec::new();
        let after = match self.direct.get(key) {
            Some((pos, direct)) => {
                shared.extend(direct.iter().cloned());
                pos + 1
            }
            None => 0,
        };
        for source in &self.override_from[after] {
            if !shared.contains(source) {
                shared.push(source.clone());
            }
        }
        shared
    }
}
