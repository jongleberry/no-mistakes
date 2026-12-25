use super::keys::literal_value;
use super::{value_at_key, PolicyWhen, WhenKind};
use serde_yaml::Value;

pub(super) fn policy_applies(value: &Value, when: &[PolicyWhen]) -> bool {
    when.iter()
        .all(|condition| condition_matches(value, condition))
}

fn condition_matches(value: &Value, condition: &PolicyWhen) -> bool {
    let selected = condition_value(value, condition);
    match condition.kind {
        Some(WhenKind::Object) => matches!(selected, Some(Value::Mapping(_))),
        None => match selected {
            Some(Value::Sequence(items)) => !items.is_empty(),
            Some(Value::String(text)) => !text.is_empty(),
            _ => false,
        },
    }
}

fn condition_value<'a>(value: &'a Value, condition: &PolicyWhen) -> Option<&'a Value> {
    if !condition.key_path.is_empty() {
        literal_value(value, &condition.key_path)
    } else if !condition.key.is_empty() {
        value_at_key(value, &condition.key)
    } else {
        None
    }
}
