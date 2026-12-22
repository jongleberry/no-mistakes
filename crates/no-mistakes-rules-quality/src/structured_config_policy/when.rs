use super::{value_at_key, Policy, PolicyWhen, WhenKind, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option};
use serde_yaml::Value;

pub(super) fn validate_policies(policies: &[Policy]) -> Result<()> {
    for (policy_index, policy) in policies.iter().enumerate() {
        for (when_index, condition) in policy.when.iter().enumerate() {
            let has_key = !condition.key.is_empty();
            let has_key_path = !condition.key_path.is_empty();
            if has_key == has_key_path {
                let detail = if has_key {
                    "specify either `key` or `keyPath`, not both"
                } else {
                    "requires `key` or a non-empty `keyPath`"
                };
                return Err(invalid(
                    RULE_ID,
                    option("policies")
                        .index(policy_index)
                        .key("when")
                        .index(when_index),
                    detail,
                ));
            }
        }
    }
    Ok(())
}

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
        condition
            .key_path
            .iter()
            .try_fold(value, |current, part| current.get(part.as_str()))
    } else if !condition.key.is_empty() {
        value_at_key(value, &condition.key)
    } else {
        None
    }
}
