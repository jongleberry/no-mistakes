use super::{GlobMatcher, ProjectPathFilter, RulePathFilter};
use no_mistakes_invocation::platform::path::normalized_os_path_starts_with;
use std::path::Path;

impl RulePathFilter {
    pub(super) fn matches_rule(
        &self,
        repo_rel: &globset::Candidate<'_>,
        project_rel: Option<&globset::Candidate<'_>>,
    ) -> bool {
        let include_project_rel =
            project_rel.is_some_and(|rel| self.include.is_match_candidate(rel));
        let exclude_project_rel =
            project_rel.is_some_and(|rel| self.exclude.is_match_candidate(rel));
        (self.include.is_empty()
            || self.include.is_match_candidate(repo_rel)
            || include_project_rel)
            && !self.exclude.is_match_candidate(repo_rel)
            && !exclude_project_rel
    }
}

impl ProjectPathFilter {
    pub(super) fn matches_project(
        &self,
        repo_rel: &globset::Candidate<'_>,
        project_rel: &globset::Candidate<'_>,
    ) -> bool {
        (self.include.is_empty()
            || self.include.is_match_candidate(repo_rel)
            || self.include.is_match_candidate(project_rel))
            && !self.exclude.is_match_candidate(repo_rel)
            && !self.exclude.is_match_candidate(project_rel)
    }
}

pub(super) fn overlapping_directory<'a>(left: &'a Path, right: &'a Path) -> Option<&'a Path> {
    if normalized_os_path_starts_with(left, right) {
        Some(left)
    } else {
        normalized_os_path_starts_with(right, left).then_some(right)
    }
}

pub(super) fn may_match_below(
    include: &GlobMatcher,
    exclude: &GlobMatcher,
    repo_rel: &str,
    project_rel: Option<&str>,
) -> bool {
    (include.may_match_below(repo_rel)
        || project_rel.is_some_and(|rel| include.may_match_below(rel)))
        && !exclude.excludes_subtree(repo_rel)
        && !project_rel.is_some_and(|rel| exclude.excludes_subtree(rel))
}
