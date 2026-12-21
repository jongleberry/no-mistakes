use super::unanalyzable_warning;
use crate::tests::Warning;
use globset::{GlobBuilder, GlobMatcher};

#[derive(Debug)]
pub(super) struct OrderedPattern {
    negated: bool,
    matcher: GlobMatcher,
}

pub(super) fn compile_pattern_list(
    patterns: &[String],
    source_file: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<OrderedPattern> {
    let mut compiled = Vec::with_capacity(patterns.len());
    for raw in patterns {
        let trimmed = raw.trim();
        let (negated, body) = trimmed
            .strip_prefix('!')
            .map_or((false, trimmed), |rest| (true, rest.trim()));
        let normalized = normalize_glob_body(body);
        if normalized.is_empty() {
            warnings.push(unanalyzable_warning(
                source_file,
                format!("ignoring blank task input pattern `{raw}`"),
            ));
            continue;
        }
        match GlobBuilder::new(&normalized)
            .literal_separator(false)
            .build()
        {
            Ok(glob) => compiled.push(OrderedPattern {
                negated,
                matcher: glob.compile_matcher(),
            }),
            Err(err) => warnings.push(unanalyzable_warning(
                source_file,
                format!("invalid task input glob `{raw}`: {err}"),
            )),
        }
    }
    compiled
}

pub(super) fn matches_ordered(patterns: &[OrderedPattern], path: &str) -> bool {
    let mut matched = false;
    for pattern in patterns {
        if pattern.matcher.is_match(path) {
            matched = !pattern.negated;
        }
    }
    matched
}

pub(super) fn normalize_rel_path(path: &str) -> String {
    no_mistakes_invocation::RepoPath::normalize_posix_relative(path.trim())
        .trim_end_matches('/')
        .to_string()
}

pub(super) fn normalize_project_root(root: Option<&str>) -> String {
    let Some(raw) = root else {
        return String::new();
    };
    let normalized = normalize_rel_path(raw);
    if normalized == "." {
        String::new()
    } else {
        normalized
    }
}

pub(super) fn join_project_root(project_root: &str, pattern: &str) -> String {
    let body = normalize_glob_body(pattern);
    if project_root.is_empty() {
        body
    } else if body.is_empty() {
        format!("{project_root}/**")
    } else {
        format!("{project_root}/{body}")
    }
}

fn normalize_glob_body(pattern: &str) -> String {
    no_mistakes_invocation::RepoPath::normalize_posix_relative(pattern.trim())
}
