pub(super) fn normalized_repository_action(uses: &str) -> Option<String> {
    if uses.contains("${{")
        || ["docker://", "./", ".\\", "$/"]
            .into_iter()
            .any(|prefix| uses.starts_with(prefix))
    {
        return None;
    }
    let (path, reference) = uses.split_once('@')?;
    if reference.is_empty() || reference.contains('@') {
        return None;
    }
    if !path.contains('\\')
        && !path.contains("//")
        && !path.starts_with('/')
        && !path.ends_with('/')
    {
        return None;
    }
    let mut parts = path.split(['/', '\\']).filter(|part| !part.is_empty());
    let owner = parts.next()?;
    let repository = parts.next()?;
    let mut normalized = String::with_capacity(uses.len());
    normalized.push_str(owner);
    normalized.push('/');
    normalized.push_str(repository);
    for part in parts {
        normalized.push('/');
        normalized.push_str(part);
    }
    normalized.push('@');
    normalized.push_str(reference);
    Some(normalized)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "policy_action_reference/tests.rs"]
mod tests;
