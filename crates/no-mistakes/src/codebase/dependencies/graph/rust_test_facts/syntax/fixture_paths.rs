use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;

pub(in super::super) fn strip_dotdot_fixture(raw: &str) -> Option<String> {
    let mut rest = no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(raw));
    while let Some(r) = rest.strip_prefix("../") {
        rest = r.to_string();
    }
    while let Some(r) = rest.strip_prefix("./") {
        rest = r.to_string();
    }
    (rest.starts_with("test-cases/") || rest.starts_with("fixtures/")).then_some(rest)
}

pub(super) fn portable_fixture_path(raw: &str) -> String {
    let slash = no_mistakes_invocation::RepoPath::slash_portable_cow(Path::new(raw));
    let normalized = normalize_path(Path::new(slash.as_ref()));
    no_mistakes_invocation::RepoPath::slash_portable_display(&normalized)
}

pub(super) fn normalize_fixture_literal(raw: &str) -> Option<String> {
    let norm = normalize_path(Path::new(raw));
    let portable = no_mistakes_invocation::RepoPath::slash_portable_display(&norm);
    strip_dotdot_fixture(&portable)
}
