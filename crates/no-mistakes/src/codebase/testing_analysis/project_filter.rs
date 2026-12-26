use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::without_dot_slash;

#[derive(Clone)]
pub struct ProjectTestFilter {
    additional: Vec<(GlobSet, Option<GlobSet>)>,
    include: GlobSet,
    /// Tests that an unread config can also own.
    possible: Option<GlobSet>,
    exclude: Option<GlobSet>,
    confirmed_include: Option<GlobSet>,
}

impl ProjectTestFilter {
    pub(crate) fn from_patterns(include: &[String], exclude: &[String]) -> Result<Self> {
        Ok(Self {
            additional: Vec::new(),
            include: compile_globset(include)?,
            possible: None,
            confirmed_include: None,
            exclude: compile_optional_globset(exclude)?,
        })
    }

    pub fn is_match(&self, rel_path: &str) -> bool {
        self.includes(rel_path) && !self.excludes(rel_path)
    }

    pub(crate) fn add_suite(&mut self, include: &[String], exclude: &[String]) -> Result<()> {
        self.additional.push((
            compile_globset(include)?,
            compile_optional_globset(exclude)?,
        ));
        Ok(())
    }

    fn primary_includes(&self, rel_path: &str) -> bool {
        self.include.is_match(rel_path)
            || self
                .possible
                .as_ref()
                .is_some_and(|possible| possible.is_match(rel_path))
    }

    pub fn includes(&self, rel_path: &str) -> bool {
        !super::snapshot_files::is_snapshot_path(rel_path)
            && (self.primary_includes(rel_path)
                || self
                    .additional
                    .iter()
                    .any(|(include, _)| include.is_match(rel_path)))
    }

    /// Whether this exclusion says that the file is no test. For a file that the
    /// project only possibly owns, it does not.
    pub(crate) fn rules_out(&self, rel_path: &str) -> bool {
        if super::snapshot_files::is_snapshot_path(rel_path) {
            return false;
        }
        (self.include.is_match(rel_path)
            || self
                .additional
                .iter()
                .any(|(include, _)| include.is_match(rel_path)))
            && self.excludes(rel_path)
    }

    pub(crate) fn with_possible(mut self, patterns: GlobSet) -> Self {
        self.possible = Some(patterns);
        self
    }

    pub(crate) fn with_confirmed_include(mut self, patterns: GlobSet) -> Self {
        self.confirmed_include = Some(patterns);
        self
    }

    pub(crate) fn matches_after_fallback(&self, path: &str) -> bool {
        self.confirmed_include
            .as_ref()
            .is_some_and(|set| set.is_match(path))
    }

    pub fn excludes(&self, rel_path: &str) -> bool {
        if self.additional.iter().any(|(include, exclude)| {
            include.is_match(rel_path) && exclude.as_ref().is_none_or(|set| !set.is_match(rel_path))
        }) {
            return false;
        }
        if !self.additional.is_empty() && !self.primary_includes(rel_path) {
            return self
                .additional
                .iter()
                .any(|(include, _)| include.is_match(rel_path));
        }
        self.exclude
            .as_ref()
            .is_some_and(|exclude| exclude.is_match(rel_path))
    }
}

pub fn fallback_test_path(rel_path: &str) -> bool {
    if super::snapshot_files::is_snapshot_path(rel_path) {
        return false;
    }
    rel_path
        .split('/')
        .any(|component| component == "__tests__")
        || rel_path
            .rsplit('/')
            .next()
            .is_some_and(|name| name.contains(".test.") || name.contains(".spec."))
}

fn compile_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(without_dot_slash(pattern))?);
    }
    Ok(builder.build()?)
}

fn compile_optional_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    compile_globset(patterns).map(Some)
}
