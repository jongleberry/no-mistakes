use super::{AssertionKind, Policy, ValueAssertion, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option, ConfigPath};

pub(super) fn policies(policies: &[Policy]) -> Result<()> {
    for (index, policy) in policies.iter().enumerate() {
        let path = || option("policies").index(index);
        for (index, condition) in policy.when.iter().enumerate() {
            let at = path().key("when").index(index);
            one_of_key(&condition.key, &condition.key_path, at)?;
        }
        for (index, assertion) in policy.value_assertions.iter().enumerate() {
            validate_assertion(assertion, || path().key("valueAssertions").index(index))?;
        }
        literal_paths(&policy.required_key_paths, path().key("requiredKeyPaths"))?;
        literal_paths(&policy.banned_key_paths, path().key("bannedKeyPaths"))?;
    }
    Ok(())
}

fn validate_assertion(assertion: &ValueAssertion, path: impl Fn() -> ConfigPath) -> Result<()> {
    // `ancestor-override-subset` selects no value, so it needs neither form.
    if assertion.kind != Some(AssertionKind::AncestorOverrideSubset) {
        one_of_key(&assertion.key, &assertion.key_path, path())?;
    } else if !assertion.key_path.is_empty() {
        let detail = "`ancestor-override-subset` does not take `keyPath`";
        return Err(invalid(RULE_ID, path(), detail));
    }
    if !assertion.from_key.is_empty() && !assertion.from_key_path.is_empty() {
        let detail = "specify either `fromKey` or `fromKeyPath`, not both";
        return Err(invalid(RULE_ID, path(), detail));
    }
    literal_paths(
        &assertion.required_key_paths,
        path().key("requiredKeyPaths"),
    )?;
    literal_paths(
        &assertion.forbidden_key_paths,
        path().key("forbiddenKeyPaths"),
    )?;
    for (index, required) in assertion.required_value_paths.iter().enumerate() {
        let at = path().key("requiredValuePaths").index(index);
        non_empty(&required.key_path, at.key("keyPath"))?;
    }
    Ok(())
}

fn one_of_key(key: &str, key_path: &[String], path: ConfigPath) -> Result<()> {
    let has_key = !key.is_empty();
    if has_key != key_path.is_empty() {
        let detail = if has_key {
            "specify either `key` or `keyPath`, not both"
        } else {
            "requires `key` or a non-empty `keyPath`"
        };
        return Err(invalid(RULE_ID, path, detail));
    }
    Ok(())
}

fn literal_paths(paths: &[Vec<String>], at: ConfigPath) -> Result<()> {
    for (index, keys) in paths.iter().enumerate() {
        non_empty(keys, at.clone().index(index))?;
    }
    Ok(())
}

fn non_empty(keys: &[String], at: ConfigPath) -> Result<()> {
    if keys.is_empty() {
        return Err(invalid(RULE_ID, at, "must list at least one key"));
    }
    Ok(())
}
