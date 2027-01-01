use super::{Options, DEFAULT_TESTS_DIR, RULE_ID};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub fn scope_findings(root: &Path, opts: &Options, config_file: &str) -> Vec<RuleFinding> {
    opts.scopes
        .iter()
        .filter_map(|scope| {
            if scope.trim().is_empty() {
                return Some(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: config_file.to_string(),
                    line: 1,
                    message: "empty scope entry in vitest-test-correspondence; use `.` to select the whole repository, or remove the empty entry".to_string(),
                    import: None,
                    target: Some(String::new()),
                });
            }
            if let Ok(path) = RepoPath::parse(scope.trim_start_matches('/')) {
                // Configured paths can be empty or excluded from the source inventory.
                if !matches!(root.join(path.as_str()).try_exists(), Ok(false)) {
                    return None;
                }
                let display = path.as_str();
                return Some(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: config_file.to_string(),
                    line: 1,
                    message: format!("{display}: configured scope does not exist. Correct the path or remove it from scopes."),
                    import: None,
                    target: Some(display.to_string()),
                });
            }
            let display = RepoPath::slash_os_display(Path::new(scope));
            Some(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: config_file.to_string(),
                line: 1,
                message: format!("{display}: configured scope escapes the repository"),
                import: None,
                target: Some(display.to_string()),
            })
        })
        .collect()
}

pub(super) fn normalized_scopes(scopes: &[String]) -> Option<Vec<RepoPath>> {
    (!scopes.is_empty()).then(|| {
        scopes
            .iter()
            .filter(|scope| !scope.trim().is_empty())
            .filter_map(|scope| RepoPath::parse(scope.trim_start_matches('/')).ok())
            .collect()
    })
}

pub(super) fn in_scopes(rel: &str, scopes: Option<&[RepoPath]>) -> bool {
    scopes.is_none_or(|scopes| {
        scopes.iter().any(|scope| {
            scope.is_root()
                || rel == scope.as_str()
                || rel
                    .strip_prefix(scope.as_str())
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    })
}

pub(super) fn normalized_tests_dir(raw: &str) -> String {
    if raw.is_empty() {
        return DEFAULT_TESTS_DIR.to_string();
    }
    let trimmed = raw.trim().trim_matches('/');
    if trimmed.is_empty() {
        return raw.to_string();
    }
    match RepoPath::parse(trimmed) {
        Ok(path) if !path.is_root() => path.as_str().to_string(),
        _ => trimmed.to_string(),
    }
}
