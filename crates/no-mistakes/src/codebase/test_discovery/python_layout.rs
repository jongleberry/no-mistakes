//! Repository facts that decide which Python files pytest collects tests from.

use super::python_support::may_define_tests;
use crate::codebase::ts_source::SourceStore;
use crate::fx::FxHashSet;
use ruff_python_ast::ModModule;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const PYTEST_CONFIGS: [&str; 7] = [
    "pytest.toml",
    ".pytest.toml",
    "pytest.ini",
    ".pytest.ini",
    "pyproject.toml",
    "tox.ini",
    "setup.cfg",
];

/// Each fact is read on first use, once for all files of a request.
pub(crate) struct PythonLayout<'a> {
    sources: &'a SourceStore,
    paths: &'a [PathBuf],
    first_party: OnceLock<FxHashSet<&'a OsStr>>,
    configs: OnceLock<Configs<'a>>,
}

/// A mention in a comment counts too. It only keeps the cautious answer.
#[derive(Default)]
struct Configs<'a> {
    renamed: Vec<&'a Path>,
    use_fixtures: bool,
}

impl<'a> PythonLayout<'a> {
    pub(crate) fn new(sources: &'a SourceStore) -> Self {
        Self {
            sources,
            paths: sources.inventory().as_paths(),
            first_party: OnceLock::new(),
            configs: OnceLock::new(),
        }
    }

    /// Whether a file that no runner collects by its name can hold tests.
    pub(crate) fn may_hold_tests(&self, path: &Path, module: &ModModule) -> bool {
        may_define_tests(module, &|name| self.is_first_party(name)) || self.renames_tests(path)
    }

    /// Whether an absolute import of `name` can find it in this repository.
    fn is_first_party(&self, name: &str) -> bool {
        let names = self.first_party.get_or_init(|| {
            let parts = self.paths.iter().flat_map(|path| path.iter());
            let stems = self.paths.iter().filter_map(|path| path.file_stem());
            parts.chain(stems).collect()
        });
        names.contains(OsStr::new(name))
    }

    /// Whether a pytest configuration above `path` collects other names.
    pub(crate) fn renames_tests(&self, path: &Path) -> bool {
        let configs = self.configs();
        configs.renamed.iter().any(|dir| path.starts_with(dir))
    }

    /// Whether a pytest configuration gives fixtures to every test.
    pub(crate) fn uses_fixtures_everywhere(&self) -> bool {
        self.configs().use_fixtures
    }

    fn configs(&self) -> &Configs<'a> {
        self.configs.get_or_init(|| {
            let mut configs = Configs::default();
            for path in self.paths {
                let name = path.file_name().and_then(OsStr::to_str);
                if !name.is_some_and(|name| PYTEST_CONFIGS.contains(&name)) {
                    continue;
                }
                let Ok(text) = self.sources.read_path(path) else {
                    continue;
                };
                if text.contains("python_functions") || text.contains("python_classes") {
                    configs.renamed.extend(path.parent());
                }
                configs.use_fixtures |= text.contains("usefixtures");
            }
            configs
        })
    }
}

/// Runners collect these names whatever the file contains.
pub(crate) fn is_python_test_name(name: &str) -> bool {
    name.starts_with("test_") || name.ends_with("_test.py") || name == "tests.py"
}
