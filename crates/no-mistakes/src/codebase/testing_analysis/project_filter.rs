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
    /// A type suite has its own exclusions, independent of the runtime tests.
    typecheck: Option<Box<Self>>,
    /// Tests that an unread config can also own.
    possible: Option<Patterns>,
    exclude: Option<Patterns>,
    confirmed_include: Option<Patterns>,
}

impl ProjectTestFilter {
    pub(crate) fn from_patterns(include: &[String], exclude: &[String]) -> Result<Self> {
        Ok(Self {
            include: Patterns::Standard(compile_globset(include)?),
            typecheck: None,
            possible: None,
            confirmed_include: None,
            exclude: compile_optional_globset(exclude)?.map(Patterns::Standard),
        })
    }

    /// Ruby Dir.glob confines a single star to one path component. Only
    /// double stars can descend through directories in the Minitest suite.
    pub(crate) fn minitest(include: &[String], exclude: &[String]) -> Result<Self> {
        fn compile(patterns: &[String]) -> Result<Patterns> {
            let mut builder = GlobSetBuilder::new();
            for pattern in patterns {
                builder.add(
                    globset::GlobBuilder::new(without_dot_slash(pattern))
                        .backslash_escape(true)
                        .literal_separator(true)
                        .build()?,
                );
            }
            Ok(Patterns::Standard(builder.build()?))
        }
        Ok(Self {
            include: compile(include)?,
            exclude: Some(compile(exclude)?),
            typecheck: None,
            possible: None,
            confirmed_include: None,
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
            typecheck: None,
            possible: optional(possible)?,
            exclude: optional(exclude)?,
        })
    }

    pub fn is_match(&self, rel_path: &str) -> bool {
        self.includes(rel_path) && !self.excludes(rel_path)
    }

    /// A type test can also match the broad runtime glob under __tests__.
    /// It participates in global setup but does not load per-file setup.
    pub(crate) fn uses_setup(
        &self,
        path: &str,
        field: super::integration::VitestSetupField,
    ) -> bool {
        field != super::integration::VitestSetupField::SetupFiles
            || !self
                .typecheck
                .as_ref()
                .is_some_and(|suite| suite.is_match(path))
    }

    pub(crate) fn with_typecheck(mut self, filter: Self) -> Self {
        self.typecheck = Some(Box::new(filter));
        self
    }

    pub fn includes(&self, rel_path: &str) -> bool {
        if super::snapshot_files::is_snapshot_path(rel_path) {
            return false;
        }
        self.primary_includes(rel_path)
            || self
                .typecheck
                .as_ref()
                .is_some_and(|suite| suite.includes(rel_path))
    }

    fn primary_includes(&self, rel_path: &str) -> bool {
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
        let excluded = self
            .exclude
            .as_ref()
            .is_some_and(|exclude| exclude.is_match(rel_path));
        let Some(suite) = &self.typecheck else {
            return excluded;
        };
        // Either suite can collect a file even when the other excludes it.
        if suite.includes(rel_path) {
            suite.excludes(rel_path) && (excluded || !self.primary_includes(rel_path))
        } else {
            excluded
        }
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
