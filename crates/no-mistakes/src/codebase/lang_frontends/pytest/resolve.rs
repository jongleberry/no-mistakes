use super::shared::defined_elsewhere;
use super::{Fixtures, Kind, LangFactMap, LangFileFacts, Scope};
use crate::codebase::test_discovery::python_layout::{is_python_test_name, PythonLayout};
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(in crate::codebase::lang_frontends) struct Links {
    /// The files whose fixtures each test file uses.
    pub(in crate::codebase::lang_frontends) providers: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    /// The files that can reach tests which `providers` does not show.
    pub(in crate::codebase::lang_frontends) unknown_users: BTreeSet<PathBuf>,
}

pub(super) type Files = BTreeMap<PathBuf, Fixtures>;
type Scopes<'a> = Vec<(&'a PathBuf, &'a Fixtures, &'a Scope)>;

/// What the requests of the test files lead to.
#[derive(Default)]
struct Requested {
    /// The definitions that run, by file and fixture name.
    definitions: BTreeSet<(PathBuf, String)>,
    /// Names that a scope imports from elsewhere.
    imported: BTreeSet<String>,
}

/// Connects each test file to its fixtures, and lists the files whose users
/// this cannot tell.
pub(in crate::codebase::lang_frontends) fn link(
    facts: &LangFactMap,
    files: &Files,
    sources: &SourceStore,
    layout: &PythonLayout<'_>,
) -> Links {
    let mut requested = Requested::default();
    let mut providers = BTreeMap::new();
    for (path, local) in files.iter().filter(|(_, file)| file.kind != Kind::Outside) {
        if let Some(file) = facts.files.get(path) {
            let targets = file_providers(file, local, facts, files, &mut requested);
            providers.insert(path.clone(), targets);
        }
    }
    let any = files.values().any(|file| file.any)
        || !files.is_empty() && layout.uses_fixtures_everywhere();
    let named = named_fixtures(files, requested.imported);
    let elsewhere = defined_elsewhere(files);
    // A plugin asks for fixtures by name too, such as `django_db_setup`. So a
    // fixture that no test here leads to is not known to be unused.
    let unrequested = |path: &Path, file: &Fixtures, name: &String| {
        let definition = (path.to_path_buf(), name.clone());
        !file.module.autouse.contains(name) && !requested.definitions.contains(&definition)
    };
    let is_unknown = |path: &Path, file: &Fixtures| match file.kind {
        Kind::Conftest => {
            let mut defined = file.module.definitions.keys();
            any || file.open
                || defined.any(|name| named.contains(name) || unrequested(path, file, name))
                || file.imported.iter().any(|(local, original)| {
                    named.contains(local)
                        || named.contains(original)
                        || elsewhere.contains(original.as_str())
                })
        }
        Kind::Test(_) if is_test_file(path) => false,
        // A plugin or a shared module: its importers decide who uses it, and a
        // hook runs for every test once `pytest_plugins` loads its module.
        _ => file.hooks || !file.module.definitions.is_empty() || !file.renamed.is_empty(),
    };
    let unknown = files.iter().filter(|(path, file)| is_unknown(path, file));
    // Whatever an unread file asks for comes from a `conftest.py` above it.
    let above_unread = sources
        .python_fixture_errors()
        .into_keys()
        .flat_map(|path| {
            let dirs = path.ancestors().skip(1);
            dirs.map(|dir| dir.join("conftest.py")).collect::<Vec<_>>()
        });
    // Pytest imports each regular package up to the first missing initializer.
    let test_packages = files
        .iter()
        .filter(|(_, file)| matches!(file.kind, Kind::Test(_) | Kind::Conftest))
        .flat_map(|(path, _)| {
            path.ancestors()
                .skip(1)
                .map(|dir| dir.join("__init__.py"))
                .take_while(|init| facts.files.contains_key(init))
        });
    Links {
        providers,
        unknown_users: unknown
            .map(|(path, _)| path.clone())
            .chain(above_unread)
            .chain(test_packages)
            .collect(),
    }
}

// Resolve dependencies from the requesting test's perspective, including
// overrides of dependencies used by an inherited fixture.
fn file_providers(
    test: &LangFileFacts,
    local: &Fixtures,
    facts: &LangFactMap,
    files: &Files,
    requested: &mut Requested,
) -> BTreeSet<PathBuf> {
    let mut targets = BTreeSet::new();
    let mut scopes = vec![(&test.path, local, &local.module)];
    for dir in test.path.ancestors().skip(1) {
        let path = dir.join("conftest.py");
        if let Some((file, provider)) = facts
            .files
            .get(&path)
            .filter(|file| file.package == test.package)
            .zip(files.get(&path))
        {
            scopes.push((&file.path, provider, &provider.module));
        }
    }
    resolve(&scopes, &mut targets, requested);
    for class in &local.classes {
        scopes.insert(0, (&test.path, local, class));
        resolve(&scopes, &mut targets, requested);
        scopes.remove(0);
    }
    targets
}

fn resolve(scopes: &Scopes<'_>, targets: &mut BTreeSet<PathBuf>, requested: &mut Requested) {
    let (_, local, requesting) = scopes[0];
    let mut pending: Vec<_> = requesting.requests.iter().map(|name| (name, 0)).collect();
    if local.kind == Kind::Test(true) {
        // The nearest override runs, but the outer `autouse` is what applies it.
        for (path, _, scope) in scopes
            .iter()
            .filter(|(_, _, scope)| !scope.autouse.is_empty())
        {
            targets.insert((*path).clone());
            pending.extend(scope.autouse.iter().map(|name| (name, 0)));
        }
    }
    let mut seen = BTreeSet::new();
    while let Some((name, start)) = pending.pop() {
        if !seen.insert((name, start)) {
            continue;
        }
        for (index, &(path, file, scope)) in scopes.iter().enumerate().skip(start) {
            let Some(args) = scope.definitions.get(name) else {
                // An imported fixture: its own file says what it uses.
                requested.imported.extend(file.imported.get(name).cloned());
                continue;
            };
            targets.insert(path.clone());
            requested.definitions.insert((path.clone(), name.clone()));
            // A fixture requesting its own name extends the next outer definition.
            pending.extend(
                args.iter()
                    .map(|arg| (arg, if arg == name { index + 1 } else { 0 })),
            );
            break;
        }
    }
}

/// Every fixture name that a test of unknown location can use, directly or
/// through another fixture. `loose` adds the imported names that known tests ask for.
fn named_fixtures(files: &Files, loose: BTreeSet<String>) -> BTreeSet<String> {
    let mut definitions: BTreeMap<&str, Vec<&[String]>> = BTreeMap::new();
    let mut pending: Vec<String> = loose.into_iter().collect();
    for (path, file) in files {
        for scope in file.classes.iter().chain([&file.module]) {
            for (name, args) in &scope.definitions {
                definitions.entry(name).or_default().push(args);
                if file.kind != Kind::Conftest && !is_test_file(path) {
                    pending.extend(args.iter().cloned());
                }
            }
            if file.kind == Kind::Outside {
                pending.extend(scope.requests.iter().cloned());
            }
        }
        pending.extend(file.loose.iter().cloned());
    }
    let mut named = BTreeSet::new();
    while let Some(name) = pending.pop() {
        if named.contains(&name) {
            continue;
        }
        let args = definitions.get(name.as_str()).into_iter().flatten();
        pending.extend(args.flat_map(|args| args.iter().cloned()));
        named.insert(name);
    }
    named
}

pub(super) fn is_test_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str());
    name.is_some_and(is_python_test_name)
}
