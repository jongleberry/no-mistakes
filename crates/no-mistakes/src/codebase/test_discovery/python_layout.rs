//! Repository facts that decide which Python files pytest collects tests from.

use super::python_support::may_define_tests;
use crate::codebase::dependencies::graph::LinkedInputs;
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashSet;
use ruff_python_ast::ModModule;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Each fact is read on first use, once for all files of a request.
pub(crate) struct PythonLayout<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    paths: &'a [PathBuf],
    bases: super::python_support::Bases,
    first_party: OnceLock<FxHashSet<&'a OsStr>>,
    configs: OnceLock<Configs<'a>>,
}

/// Plugin options are parsed. Other mentions, even in comments, keep the cautious answer.
#[derive(Default)]
struct Configs<'a> {
    patterns: Vec<(&'a Path, &'a LinkedInputs, Vec<String>)>,
    testpaths: OnceLock<Vec<(PathBuf, Vec<PathBuf>)>>,
    renamed: Vec<&'a Path>,
    doctests: Vec<&'a Path>,
    use_fixtures: bool,
    plugins: FxHashSet<String>,
    django: Vec<&'a Path>,
}

impl<'a> PythonLayout<'a> {
    pub(crate) fn new(root: &'a Path, sources: &'a SourceStore) -> Self {
        Self {
            root,
            sources,
            paths: sources.inventory().as_paths(),
            bases: Default::default(),
            first_party: OnceLock::new(),
            configs: OnceLock::new(),
        }
    }

    /// Whether a discovered file can hold tests under the local pytest configuration.
    pub(crate) fn may_hold_tests(&self, path: &Path, source: &str, module: &ModModule) -> bool {
        let named = path
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(is_python_test_name);
        if !named
            && self
                .bases
                .isolated_run_test(self.sources, path, &module.body)
        {
            return self.renames_tests(path) || self.runs_doctests(path, source);
        }
        let first_party = |name: &str| self.is_first_party(name);
        may_define_tests(named, module, &first_party, &|level, name| {
            self.bases
                .may_supply(self.sources, path, level, name, &first_party)
        }) || self.renames_tests(path)
            || self.runs_doctests(path, source)
    }

    /// Whether a pytest configuration above `path` can run the examples in
    /// `source`, as `addopts = --doctest-modules` does for every `.py` file.
    pub(crate) fn runs_doctests(&self, path: &Path, source: &str) -> bool {
        let below = |dir: &&Path| path.starts_with(dir);
        source.contains(">>>") && self.configs().doctests.iter().any(below)
    }

    /// Whether an absolute import of `name` can find it in this repository.
    fn is_first_party(&self, name: &str) -> bool {
        let names = self.first_party.get_or_init(|| {
            let modules = self.paths.iter().filter_map(|path| {
                let module = path.strip_prefix(self.root).ok()?;
                let is_python = module.extension().is_some_and(|name| name == "py");
                is_python.then_some(module)
            });
            modules
                .flat_map(|module| {
                    let folders = module.parent().into_iter().flat_map(Path::iter);
                    folders.chain(module.file_stem())
                })
                .collect()
        });
        names.contains(OsStr::new(name))
    }

    /// Whether a pytest configuration above `path` collects other names.
    pub(crate) fn renames_tests(&self, path: &Path) -> bool {
        self.configs()
            .renamed
            .iter()
            .any(|dir| path.starts_with(dir))
    }

    /// Whether a pytest configuration gives fixtures to every test.
    pub(crate) fn uses_fixtures_everywhere(&self) -> bool {
        self.configs().use_fixtures
    }

    pub(crate) fn configured_plugins(&self) -> &FxHashSet<String> {
        &self.configs().plugins
    }

    pub(crate) fn add_testpath_links(&self, path: &Path, links: &mut Vec<PathBuf>) {
        // Plugin discovery needs configuration warnings but no alias expansion.
        let configs = self.configs();
        let paths = configs.testpaths.get_or_init(|| {
            let mut paths = Vec::new();
            for (base, inputs, names) in &configs.patterns {
                for name in names {
                    testpaths::record(base, name, inputs, self.paths, &mut paths);
                }
            }
            paths
        });
        for (dir, crossed) in paths {
            if path.starts_with(dir) {
                links.extend_from_slice(crossed);
            }
        }
    }

    pub(super) fn has_django_setup(&self, path: &Path) -> bool {
        self.configs()
            .django
            .iter()
            .any(|dir| path.starts_with(dir))
    }

    fn configs(&self) -> &Configs<'a> {
        self.configs.get_or_init(|| {
            let mut configs = Configs::default();
            let sources = self.sources;
            for path in self.paths {
                let name = path.file_name().and_then(OsStr::to_str);
                if !name.is_some_and(|name| options::PYTEST_CONFIGS.contains(&name)) {
                    continue;
                }
                let text = match sources.read_source_path(path) {
                    Ok(text) => text,
                    // It can rename tests, run doctests or give fixtures to all.
                    Err(error) => {
                        sources.record_python_error(path, error.to_string());
                        configs.renamed.extend(path.parent());
                        configs.doctests.extend(path.parent());
                        configs.use_fixtures = true;
                        configs.django.extend(path.parent());
                        continue;
                    }
                };
                if text.contains("python_functions") || text.contains("python_classes") {
                    configs.renamed.extend(path.parent());
                }
                if text.contains("doctest") {
                    configs.doctests.extend(path.parent());
                }
                configs.use_fixtures |= text.contains("usefixtures");
                let plan_links = sources.plan_links.get();
                let links = plan_links.filter(|_| text.contains("testpaths"));
                let django = text.contains("DJANGO_SETTINGS_MODULE");
                if links.is_none() && !text.contains("addopts") && !django {
                    continue;
                }
                let options = options::parse(path, &text).unwrap_or_default();
                if options.django {
                    configs.django.extend(path.parent());
                }
                if let Some(links) = links {
                    let base = path.parent().unwrap_or(self.root);
                    configs.patterns.push((base, links, options.testpaths));
                }
                if text.contains("addopts") {
                    match options.plugins {
                        Some(names) => configs.plugins.extend(names),
                        None => {
                            sources.record_python_error(path, "unresolved pytest addopts".into());
                        }
                    }
                }
            }
            configs
        })
    }
}

/// Conventional test names can hold generated tests.
#[doc(hidden)]
pub fn is_python_test_name(name: &str) -> bool {
    name.starts_with("test_") || name.ends_with("_test.py") || name == "tests.py"
}

#[path = "python_options.rs"]
mod options;
#[path = "python_testpaths.rs"]
mod testpaths;
