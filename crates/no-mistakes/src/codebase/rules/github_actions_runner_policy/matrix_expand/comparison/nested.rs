use super::{values_equal, ComparisonBudget, Match};
use serde_yaml::{Mapping, Value};

impl ComparisonBudget {
    pub(super) fn compare_values(&self, left: &Value, right: &Value, nested_subset: bool) -> Match {
        let a = self.uncertainty(left);
        let b = self.uncertainty(right);
        let reason = a.or(b);
        let nested = matches!(
            (left, right),
            (Value::Mapping(_), Value::Mapping(_)) | (Value::Sequence(_), Value::Sequence(_))
        );
        if reason.is_none() && (!nested_subset || !nested) {
            return if values_equal(left, right) { Match::Yes } else { Match::No };
        }
        if let Some(reason) = reason {
            if opaque(left, a) || opaque(right, b) {
                return Match::Uncertain(reason);
            }
        }
        match (left, right) {
            (Value::Sequence(left), Value::Sequence(right)) if left.len() == right.len() => {
                compare_all(left.iter().zip(right).map(|(l, r)| self.compare_values(l, r, nested_subset)), None)
            }
            (Value::Mapping(left), Value::Mapping(right)) => self.compare_mappings(left, right, nested_subset),
            _ => Match::No,
        }
    }

    fn compare_mappings(&self, left: &Mapping, right: &Mapping, nested_subset: bool) -> Match {
        if left.keys().chain(right.keys()).any(|key| self.uncertainty(key).is_some()) {
            let shared = left.iter().filter_map(|(key, value)| {
                if key.as_str() == Some("<<") || self.uncertainty(key).is_some() {
                    return None;
                }
                right.get(key).map(|other| self.compare_values(value, other, nested_subset))
            });
            return compare_all(shared, Some("a dynamic matrix key"));
        }
        let left_merges = left.contains_key("<<");
        let right_merges = right.contains_key("<<");
        if !left_merges && right.keys().any(|key| key.as_str() != Some("<<") && !left.contains_key(key)) {
            return Match::No;
        }
        let merge = (left_merges || right_merges).then_some("a YAML merge key");
        if nested_subset {
            let filters = right.iter().filter(|(key, _)| key.as_str() != Some("<<")).map(|(key, value)| {
                match left.get(key) {
                    Some(original) => self.compare_values(original, value, true),
                    None => Match::Uncertain("a YAML merge key"),
                }
            });
            return compare_all(filters, merge);
        }
        let shared = left.iter().filter(|(key, _)| key.as_str() != Some("<<")).map(|(key, value)| {
            match right.get(key) {
                Some(other) => self.compare_values(value, other, nested_subset),
                None if right_merges => Match::Uncertain("a YAML merge key"),
                None => Match::No,
            }
        });
        compare_all(shared, merge)
    }

    fn uncertainty(&self, value: &Value) -> Option<&'static str> {
        self.visited.get(&std::ptr::from_ref(value).addr()).and_then(|work| work.uncertain)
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
            Match::Uncertain(reason) => { uncertain.get_or_insert(reason); }
        }
    }
    uncertain.map_or(Match::Yes, Match::Uncertain)
}
