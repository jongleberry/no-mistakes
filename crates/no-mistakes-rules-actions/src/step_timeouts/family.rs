pub fn family_of(uses: &str) -> Option<String> {
    let trimmed = uses.trim();
    if trimmed.is_empty() || trimmed.contains("${{") {
        return None;
    }
    let family = if trimmed.starts_with(['.', '/']) {
        trimmed.trim_end_matches('/')
    } else {
        trimmed
            .split_once('@')
            .map_or(trimmed, |(family, _)| family)
            .trim_end_matches('/')
    };
    if family.is_empty() || family.contains(['*', '?', '[']) {
        return None;
    }
    Some(canonicalize_family(family))
}

fn canonicalize_family(family: &str) -> String {
    if family.starts_with(['.', '/']) || family.contains("://") {
        return family.to_string();
    }
    let Some((owner, rest)) = family.split_once('/') else {
        return family.to_string();
    };
    let (repo, subpath) = rest.split_once('/').unwrap_or((rest, ""));
    let owner = owner.to_ascii_lowercase();
    let repo = repo.to_ascii_lowercase();
    if subpath.is_empty() {
        format!("{owner}/{repo}")
    } else {
        format!("{owner}/{repo}/{subpath}")
    }
}
