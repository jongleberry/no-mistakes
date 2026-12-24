use super::{AssertionKind, Policy, ValueAssertion, ASSERTION_KINDS, RULE_ID};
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

/// An unknown `kind` is already rejected while the options are read.
fn validate_assertion(assertion: &ValueAssertion, path: impl Fn() -> ConfigPath) -> Result<()> {
    let Some(kind) = assertion.kind else {
        let detail = format!("requires `kind`, one of {ASSERTION_KINDS}");
        return Err(invalid(RULE_ID, path().key("kind"), detail));
    };
    if let Some(key_path) = &assertion.key_path {
        if kind == AssertionKind::AncestorOverrideSubset {
            let detail = "`ancestor-override-subset` does not take `keyPath`";
            return Err(invalid(RULE_ID, path(), detail));
        }
        if !assertion.key.is_empty() {
            let detail = "specify either `key` or `keyPath`, not both";
            return Err(invalid(RULE_ID, path(), detail));
        }
        non_empty(key_path, path().key("keyPath"))?;
    }
    if kind != AssertionKind::AncestorOverrideSubset {
        let key_path = assertion.key_path.as_deref().unwrap_or_default();
        one_of_key(&assertion.key, key_path, path())?;
    }
    if kind == AssertionKind::Equals && assertion.value.is_none() {
        let detail = "`equals` requires a `value` that is not null";
        return Err(invalid(RULE_ID, path().key("value"), detail));
    }
    if let Some(from_key_path) = &assertion.from_key_path {
        if !assertion.from_key.is_empty() {
            let detail = "specify either `fromKey` or `fromKeyPath`, not both";
            return Err(invalid(RULE_ID, path(), detail));
        }
        non_empty(from_key_path, path().key("fromKeyPath"))?;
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
