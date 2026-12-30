use super::patterns::prefix_globs;
use no_mistakes_testing_engine::vitest_project_merge::SuitePatterns;
use std::path::Path;

#[derive(Clone, Default)]
pub(super) struct Suites {
    pub in_source: Vec<SourceList>,
    typecheck: Option<Suite>,
    benchmark: Option<Suite>,
}

#[derive(Clone, Default)]
pub(super) struct Suite {
    pub unresolved: Option<std::path::PathBuf>,
    // A project replaces the scalar flag, but inherits unresolved patterns.
    pub enabled: Option<Result<bool, std::path::PathBuf>>,
    pub include: Option<Vec<String>>,
    pub exclude: Option<Vec<String>>,
}

#[derive(Clone)]
pub(super) struct SourceList {
    pub source: super::ListSource,
    pub line: u32,
    pub incomplete: bool,
}

impl Suites {
    pub fn set_source(&mut self, source: super::ListSource, line: u32, incomplete: bool) {
        self.in_source = vec![SourceList {
            source,
            line,
            incomplete,
        }];
    }

    pub fn get_mut(&mut self, key: &str) -> &mut Suite {
        if key == "typecheck" {
            &mut self.typecheck
        } else {
            &mut self.benchmark
        }
        .get_or_insert_default()
    }

    pub fn overlay(&mut self, next: Self) {
        if !next.in_source.is_empty() {
            self.in_source = next.in_source;
        }
        self.typecheck = next.typecheck.or(self.typecheck.take());
        self.benchmark = next.benchmark.or(self.benchmark.take());
    }

    pub fn merged_project(mut self, next: Self, may_inherit: bool) -> Self {
        if !may_inherit {
            self.typecheck = None;
        }
        self.merged(next)
    }

    pub fn merged(mut self, next: Self) -> Self {
        self.in_source.extend(next.in_source);
        for (base, next) in [
            (&mut self.typecheck, next.typecheck),
            (&mut self.benchmark, next.benchmark),
        ] {
            if let Some(next) = next {
                let base = base.get_or_insert_default();
                base.unresolved = next.unresolved.or(base.unresolved.take());
                base.enabled = next.enabled.or(base.enabled.take());
                if let Some(include) = next.include {
                    base.include.get_or_insert_default().extend(include);
                }
                if let Some(exclude) = next.exclude {
                    base.exclude.get_or_insert_default().extend(exclude);
                }
            }
        }
        self
    }

    pub fn patterns(
        self,
        root: &Path,
        project: &Path,
        defaults: Option<&[String]>,
    ) -> Vec<SuitePatterns> {
        [
            (self.typecheck, "typecheck", "{test,spec}-d"),
            (self.benchmark, "benchmark", "{bench,benchmark}"),
        ]
        .into_iter()
        .filter_map(|(suite, name, suffix)| {
            let suite = suite?;
            let enabled = suite.enabled.transpose();
            let runs = matches!(enabled, Ok(Some(true)));
            let unresolved = suite.unresolved.or_else(|| enabled.err());
            // Explicit patterns also name tests run via --typecheck or vitest bench.
            let include = suite
                .include
                .or_else(|| {
                    runs.then(|| {
                        vec![format!(
                            "**/*.{suffix}.{{js,jsx,ts,tsx,mjs,mjsx,mts,mtsx,cjs,cjsx,cts,ctsx}}"
                        )]
                    })
                })
                .or_else(|| unresolved.as_ref().map(|_| Vec::new()))?;
            let exclude = suite
                .exclude
                .unwrap_or_else(|| vec!["**/node_modules/**".into(), "**/.git/**".into()]);
            let runs_by_default = name == "typecheck" && runs && unresolved.is_none();
            Some(SuitePatterns {
                runtime_include: defaults.filter(|_| runs_by_default).map(|patterns| {
                    prefix_globs(root, project, &super::merge::runtime_defaults(patterns))
                }),
                runs_by_default,
                unresolved: unresolved.map(|path| {
                    (
                        crate::codebase::ts_source::relative_slash_path(root, &path),
                        name,
                    )
                }),
                include: prefix_globs(root, project, &include),
                exclude: prefix_globs(root, project, &exclude),
            })
        })
        .collect()
    }
}
