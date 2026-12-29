use anyhow::Result;
use globset::{GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::{runner_glob, without_dot_slash};

use no_mistakes_rule_kernel::workspace_glob::VitestGlobSet;

#[derive(Clone)]
enum Patterns {
    Standard(GlobSet),
    Vitest(VitestGlobSet),
}

impl Patterns {
    fn is_match(&self, path: &str) -> bool {
        match self {
            Self::Standard(set) => set.is_match(path),
            Self::Vitest(set) => set.is_match(path),
        }
    }
}

#[derive(Clone)]
pub struct ProjectTestFilter {
    include: Patterns,
    /// Tests that an unread config can also own.
    possible: Option<Patterns>,
    exclude: Option<Patterns>,
    confirmed_include: Option<Patterns>,
}

impl ProjectTestFilter {
    pub(crate) fn from_patterns(include: &[String], exclude: &[String]) -> Result<Self> {
        Ok(Self {
            include: Patterns::Standard(compile_globset(include)?),
            possible: None,
            confirmed_include: None,
            exclude: compile_optional_globset(exclude)?.map(Patterns::Standard),
        })
    }

    pub(crate) fn vitest(
        include: &[String],
        exclude: &[String],
        possible: &[String],
    ) -> Result<Self> {
        let include = Patterns::Vitest(VitestGlobSet::build(include)?);
        let optional = |patterns: &[String]| {
            (!patterns.is_empty())
                .then(|| VitestGlobSet::build(patterns).map(Patterns::Vitest))
                .transpose()
        };
        Ok(Self {
            confirmed_include: (!possible.is_empty()).then(|| include.clone()),
            include,
            possible: optional(possible)?,
            exclude: optional(exclude)?,
        })
    }

    pub fn is_match(&self, rel_path: &str) -> bool {
        self.includes(rel_path)
            && self
                .exclude
                .as_ref()
                .is_none_or(|exclude| !exclude.is_match(rel_path))
    }

    pub fn includes(&self, rel_path: &str) -> bool {
        if super::snapshot_files::is_snapshot_path(rel_path) {
            return false;
        }
        self.include.is_match(rel_path)
            || self
                .possible
                .as_ref()
                .is_some_and(|possible| possible.is_match(rel_path))
    }

    /// Whether this exclusion says that the file is no test. For a file that the
    /// project only possibly owns, it does not.
    pub(crate) fn rules_out(&self, rel_path: &str) -> bool {
        if super::snapshot_files::is_snapshot_path(rel_path) {
            return false;
        }
        self.include.is_match(rel_path) && self.excludes(rel_path)
    }

    pub(crate) fn with_possible(mut self, patterns: GlobSet) -> Self {
        self.possible = Some(Patterns::Standard(patterns));
        self
    }

    pub(crate) fn with_confirmed_include(mut self, patterns: GlobSet) -> Self {
        self.confirmed_include = Some(Patterns::Standard(patterns));
        self
    }

    pub(crate) fn matches_after_fallback(&self, path: &str) -> bool {
        self.confirmed_include
            .as_ref()
            .is_some_and(|set| set.is_match(path))
    }

    pub fn excludes(&self, rel_path: &str) -> bool {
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
        builder.add(runner_glob(without_dot_slash(pattern))?);
    }
    Ok(builder.build()?)
}

fn compile_optional_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    compile_globset(patterns).map(Some)
}
