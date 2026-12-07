use super::{values_equal, ComparisonBudget, Match};
use crate::runner_policy::matrix::scalar_string;
use rustc_hash::FxHashMap;
use serde_yaml::{Mapping, Value};

impl ComparisonBudget {
    pub(super) fn compare_values(&self, left: &Value, right: &Value) -> Match {
        let a = self.uncertainty(left);
        let b = self.uncertainty(right);
        let reason = a.or(b);
        let nested = matches!(
            (left, right),
            (Value::Mapping(_), Value::Mapping(_)) | (Value::Sequence(_), Value::Sequence(_))
        );
        if reason.is_none() && !nested {
            return if values_equal(left, right) {
                Match::Yes
            } else {
                Match::No
            };
        }
        if let Some(reason) = reason {
            if opaque(left, a) || opaque(right, b) {
                return Match::Uncertain(reason);
            }
        }
        match (left, right) {
            (Value::Sequence(left), Value::Sequence(right)) if left.len() == right.len() => {
                compare_all(
                    left.iter()
                        .zip(right)
                        .map(|(l, r)| self.compare_values(l, r)),
                    None,
                )
            }
            (Value::Mapping(left), Value::Mapping(right)) => self.compare_mappings(left, right),
            _ => Match::No,
        }
    }

    fn compare_mappings(&self, left: &Mapping, right: &Mapping) -> Match {
        let left_merges = left.contains_key("<<");
        let dynamic_keys = left
            .keys()
            .chain(right.keys())
            .any(|key| self.uncertainty(key).is_some());
        let right_merges = right.contains_key("<<");
        let (index, left_unnormalized) = self.normalize_mapping_keys(left);
        let base_uncertain = if dynamic_keys {
            Some("a dynamic matrix key")
        } else if left_merges || right_merges {
            Some("a YAML merge key")
        } else {
            None
        };
        if !left_merges
            && !left_unnormalized
            && right.iter().any(|(key, _)| {
                key.as_str() != Some("<<")
                    && self.uncertainty(key).is_none()
                    && matches!(
                        lookup_normalized(&index, left_unnormalized, key),
                        NormalizedLookup::Missing
                    )
            })
        {
            return Match::No;
        }
        let matches = right
            .iter()
            .filter(|(key, _)| key.as_str() != Some("<<") && self.uncertainty(key).is_none())
            .map(
                |(key, value)| match lookup_normalized(&index, left_unnormalized, key) {
                    NormalizedLookup::Found(original) => self.compare_values(original, value),
                    NormalizedLookup::Missing => Match::Uncertain(if dynamic_keys {
                        "a dynamic matrix key"
                    } else {
                        "a YAML merge key"
                    }),
                    NormalizedLookup::Ambiguous => Match::Uncertain(if dynamic_keys {
                        "a dynamic matrix key"
                    } else {
                        "a non-normalizable matrix key"
                    }),
                },
            );
        compare_all(matches, base_uncertain)
    }

    fn normalize_mapping_keys<'a>(
        &self,
        left: &'a Mapping,
    ) -> (FxHashMap<String, Option<&'a Value>>, bool) {
        let mut index = FxHashMap::default();
        let mut left_unnormalized = false;
        for (key, value) in left {
            if key.as_str() == Some("<<") {
                continue;
            }
            if self.uncertainty(key).is_some() {
                left_unnormalized = true;
                continue;
            }
            let Some(name) = scalar_string(key).map(|s| s.to_ascii_lowercase()) else {
                left_unnormalized = true;
                continue;
            };
            index
                .entry(name)
                .and_modify(|slot| *slot = None)
                .or_insert(Some(value));
        }
        (index, left_unnormalized)
    }

    fn uncertainty(&self, value: &Value) -> Option<&'static str> {
        self.visited
            .get(&std::ptr::from_ref(value).addr())
            .and_then(|work| work.uncertain)
    }
}

enum NormalizedLookup<'a> {
    Found(&'a Value),
    Missing,
    Ambiguous,
}

fn lookup_normalized<'a>(
    index: &FxHashMap<String, Option<&'a Value>>,
    left_unnormalized: bool,
    key: &Value,
) -> NormalizedLookup<'a> {
    let Some(name) = scalar_string(key).map(|s| s.to_ascii_lowercase()) else {
        return NormalizedLookup::Ambiguous;
    };
    match index.get(&name) {
        Some(Some(value)) => NormalizedLookup::Found(value),
        Some(None) => NormalizedLookup::Ambiguous,
        None if left_unnormalized => NormalizedLookup::Ambiguous,
        None => NormalizedLookup::Missing,
    }
}

fn opaque(value: &Value, uncertain: Option<&str>) -> bool {
    uncertain.is_some() && matches!(value, Value::String(_) | Value::Tagged(_))
}

fn compare_all(matches: impl Iterator<Item = Match>, mut uncertain: Option<&'static str>) -> Match {
    for item in matches {
        match item {
            Match::Yes => {}
            Match::No => return Match::No,
            Match::Uncertain(reason) => {
                uncertain.get_or_insert(reason);
            }
        }
    }
    uncertain.map_or(Match::Yes, Match::Uncertain)
}
