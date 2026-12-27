//! pytest fixtures: which `conftest.py` files each test file uses.

mod conftest;
mod loose;
pub(crate) mod names;
mod parameters;
mod plugins;
mod reader;
mod resolve;
mod shared;
pub(super) mod templates;
pub(super) use resolve::{link, Links};

use super::{LangFactMap, LangFileFacts};
use crate::codebase::test_discovery::python_layout::{is_python_test_name, PythonLayout};
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    Conftest,
    /// A file with a test name, or one below a `tests` folder. The flag says it
    /// can hold tests.
    Test(bool),
    /// Any other file that mentions fixtures or tests, such as a plugin.
    #[default]
    Outside,
}

#[derive(Debug, Default)]
pub(super) struct Fixtures {
    /// Same-name requests start outside the defining fixture scope.
    extensions: BTreeSet<u32>,
    /// Parameter offsets supplied by pytest patch fixtures.
    pub(super) patch_params: BTreeSet<u32>,
    pub(super) plugins: BTreeSet<String>,
    templates: BTreeSet<std::path::PathBuf>,
    kind: Kind,
    module: Scope,
    classes: Vec<Scope>,
    /// Module-level names from elsewhere, with their original names.
    imported: BTreeMap<String, String>,
    /// Fixtures used by tests that this file does not identify.
    loose: BTreeSet<String>,
    /// Functions whose fixture has another name or a computed one, that stand in
    /// a block or a function, or whose decorator is only named like a fixture.
    renamed: BTreeSet<String>,
    /// Functions with a decorator from elsewhere, which can make them fixtures.
    decorated: BTreeSet<String>,
    /// A function of the file creates a fixture and can return it.
    factory: bool,
    /// Module-level names bound to a value that `conftest::runs` accepts: a call
    /// or a subscript outside the plain modules, a condition, `await` or `:=`.
    computed: BTreeSet<String>,
    /// The file can use a fixture of any name.
    any: bool,
    /// The file mentions a hook, which can reach every test.
    hooks: bool,
    /// A `conftest.py` that reaches tests in a way no fixture name shows.
    open: bool,
}

#[derive(Debug, Default)]
struct Scope {
    direct_params: BTreeSet<String>,
    methods: BTreeSet<u32>,
    definitions: BTreeMap<String, Vec<String>>,
    autouse: BTreeSet<String>,
    requests: Vec<String>,
    dynamic_name: bool,
}

fn has_pytest_markers(source: &str) -> bool {
    source.contains("def pytest_") || source.contains("fixture") || source.contains("def test")
}

pub(crate) fn parse_gap_message(error: &str) -> String {
    format!("Cannot parse Python source: {error}. Import and reference edges may be incomplete.")
}

/// Share the tree with test discovery for potential helpers. Other trees can
/// be dropped as soon as both fixture and import facts have been read.
pub(super) fn parse(
    path: &Path,
    source: &str,
    sources: &SourceStore,
    gaps: &dashmap::DashMap<std::path::PathBuf, String>,
) -> Option<std::sync::Arc<ruff_python_ast::ModModule>> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let in_tests = path.ancestors().any(|dir| dir.ends_with("tests"));
    let named = name == "conftest.py" || is_python_test_name(name);
    let parsed = if in_tests || named {
        sources.python_module(path, source)
    } else {
        crate::codebase::ts_source::parse_python(source).map(std::sync::Arc::new)
    };
    parsed
        .map_err(|error| {
            gaps.insert(path.to_owned(), parse_gap_message(&error));
            if in_tests || named || has_pytest_markers(source) {
                sources.record_python_error(path, error);
            }
        })
        .ok()
}

pub(super) fn extract(
    path: &Path,
    source: &str,
    sources: &SourceStore,
    layout: &PythonLayout<'_>,
    parsed: Option<&ruff_python_ast::ModModule>,
) -> Option<Fixtures> {
    let name = path.file_name()?.to_str()?;
    let conftest = name == "conftest.py";
    let named = is_python_test_name(name);
    let in_tests = path.ancestors().any(|dir| dir.ends_with("tests"));
    let planned = conftest || named || in_tests;
    let hooks = source.contains("def pytest_");
    let loader = source.contains("FileSystemLoader");
    let pytest = planned || has_pytest_markers(source) || source.contains("pytest_plugins");
    if !pytest && !loader {
        return None;
    }
    let module = parsed?;
    if !pytest {
        let templates = templates::directories(path, module);
        return (!templates.is_empty()).then_some(Fixtures {
            templates,
            ..Fixtures::default()
        });
    }
    let kind = match (conftest, planned) {
        (true, _) => Kind::Conftest,
        (_, true) => Kind::Test(layout.may_hold_tests(path, source, module)),
        _ => Kind::Outside,
    };
    let mut facts = reader::Reader::read(module, kind, layout.renames_tests(path));
    facts.hooks = hooks;
    if source.contains("pytest_plugins") {
        facts.plugins = plugins::declared(module);
    }
    if loader {
        facts.templates = templates::directories(path, module);
    }
    let computed =
        facts.module.dynamic_name || facts.classes.iter().any(|scope| scope.dynamic_name);
    if planned && computed {
        sources.record_python_error(path, "unresolved non-literal pytest fixture name".into());
    }
    Some(facts)
}

pub(super) fn overrides_fixture(
    name: &str,
    offset: u32,
    imported: impl Fn(&Path) -> Option<(std::path::PathBuf, String)>,
    path: &Path,
    files: &resolve::Files,
    facts: &LangFactMap,
) -> bool {
    let Some(test) = facts.files.get(path) else {
        return false;
    };
    std::iter::once(path.to_owned())
        .chain(path.ancestors().skip(1).map(|dir| dir.join("conftest.py")))
        .filter(|provider| {
            provider != path
                || !files
                    .get(path)
                    .is_some_and(|f| f.extensions.contains(&offset))
        })
        .any(|provider| {
            files.get(&provider).is_some_and(|file| {
                (file.module.definitions.contains_key(name)
                    || file.imported.contains_key(name)
                        && imported(&provider).is_some_and(|(path, original)| {
                            files
                                .get(&path)
                                .is_some_and(|f| f.module.definitions.contains_key(&original))
                        }))
                    && facts
                        .files
                        .get(&provider)
                        .is_some_and(|file| file.package == test.package)
            })
        })
}
