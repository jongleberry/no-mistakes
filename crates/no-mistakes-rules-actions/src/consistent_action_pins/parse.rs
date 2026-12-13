#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct VersionTag {
    core: Vec<u64>,
    stage: ReleaseStage,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ReleaseStage {
    Prerelease(Vec<PreIdent>),
    Release,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PreIdent {
    Numeric(u64),
    Text(String),
}

/// Parses `owner/repo[/path]@<40-char-sha>` while excluding local `./` and `docker://` refs.
pub fn parse_action_pin(uses_value: &str) -> Option<(String, String)> {
    let trimmed = uses_value.trim();
    if trimmed.starts_with("./") || trimmed.starts_with("../") || trimmed.starts_with("docker://") {
        return None;
    }
    let (action_raw, ref_part) = trimmed.rsplit_once('@')?;
    if ref_part.len() != 40 || !ref_part.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    if action_raw.contains("://")
        || action_raw.contains("${{")
        || action_raw.bytes().any(|byte| byte.is_ascii_whitespace())
    {
        return None;
    }
    let segments: Vec<&str> = action_raw.split('/').collect();
    if segments.len() < 2
        || segments
            .iter()
            .any(|segment| segment.is_empty() || matches!(*segment, "." | ".."))
    {
        return None;
    }
    let mut canonical = format!(
        "{}/{}",
        segments[0].to_ascii_lowercase(),
        segments[1].to_ascii_lowercase()
    );
    for segment in &segments[2..] {
        canonical.push('/');
        canonical.push_str(segment);
    }
    Some((canonical, ref_part.to_ascii_lowercase()))
}

/// Parses a trailing `# vN` / `# v1.2.3` / `# 2026.10.09` comment for version ranking.
pub(super) fn parse_version_comment(comment: &str) -> Option<(VersionTag, String)> {
    let body = comment.trim().strip_prefix('#')?.trim();
    if body.is_empty() {
        return None;
    }
    let (before_build, build) = match body.split_once('+') {
        Some((head, tail)) => (head, Some(tail)),
        None => (body, None),
    };
    if let Some(meta) = build {
        if meta.is_empty()
            || !meta
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
        {
            return None;
        }
    }
    let (version_raw, prerelease_raw) = match before_build.split_once('-') {
        Some((head, tail)) => (head, Some(tail)),
        None => (before_build, None),
    };
    let digits_part = version_raw
        .strip_prefix('v')
        .or_else(|| version_raw.strip_prefix('V'))
        .unwrap_or(version_raw);
    let mut core = Vec::new();
    for segment in digits_part.split('.') {
        if segment.is_empty() || !segment.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        core.push(segment.parse::<u64>().ok()?);
    }
    while core.len() > 1 && core.last() == Some(&0) {
        core.pop();
    }
    let stage = match prerelease_raw {
        Some(raw) => ReleaseStage::Prerelease(parse_prerelease(raw)?),
        None => ReleaseStage::Release,
    };
    Some((VersionTag { core, stage }, format!("# {body}")))
}

fn parse_prerelease(raw: &str) -> Option<Vec<PreIdent>> {
    let mut parts = Vec::new();
    for segment in raw.split('.') {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        {
            return None;
        }
        if segment.bytes().all(|byte| byte.is_ascii_digit()) {
            parts.push(PreIdent::Numeric(segment.parse::<u64>().ok()?));
        } else {
            parts.push(PreIdent::Text(segment.to_string()));
        }
    }
    Some(parts)
}
