use super::{values_equal, ComparisonBudget, Match};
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
            return if values_equal(left, right) { Match::Yes } else { Match::No };
        }
        if let Some(reason) = reason {
            if opaque(left, a) || opaque(right, b) {
                return Match::Uncertain(reason);
            }
        }
        match (left, right) {
            (Value::Sequence(left), Value::Sequence(right)) if left.len() == right.len() => {
                compare_all(left.iter().zip(right).map(|(l, r)| self.compare_values(l, r)), None)
            }
            (Value::Mapping(left), Value::Mapping(right)) => self.compare_mappings(left, right),
            _ => Match::No,
        }
    }

    fn compare_mappings(&self, left: &Mapping, right: &Mapping) -> Match {
        let left_merges = left.contains_key("<<");
        if left.keys().chain(right.keys()).any(|key| self.uncertainty(key).is_some()) {
            let left_dynamic = left_merges || left.keys().any(|key| self.uncertainty(key).is_some());
            if !left_dynamic
                && right.keys().any(|key| {
                    key.as_str() != Some("<<") && self.uncertainty(key).is_none() && !left.contains_key(key)
                })
            {
                return Match::No;
            }
            let shared = left.iter().filter_map(|(key, value)| {
                if key.as_str() == Some("<<") || self.uncertainty(key).is_some() {
                    return None;
                }
                right.get(key).map(|other| self.compare_values(value, other))
            });
            return compare_all(shared, Some("a dynamic matrix key"));
        }
        let right_merges = right.contains_key("<<");
        if !left_merges && right.keys().any(|key| key.as_str() != Some("<<") && !left.contains_key(key)) {
            return Match::No;
        }
        let merge = (left_merges || right_merges).then_some("a YAML merge key");
        let filters = right.iter().filter(|(key, _)| key.as_str() != Some("<<")).map(|(key, value)| {
            match left.get(key) {
                Some(original) => self.compare_values(original, value),
                None => Match::Uncertain("a YAML merge key"),
            }
        });
        compare_all(filters, merge)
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
