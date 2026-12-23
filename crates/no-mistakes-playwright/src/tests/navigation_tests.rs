use crate::navigation::{self, FileNavigation, NavigationModules};
use crate::test_support::fixture_path;
use no_mistakes_ts_facts::ast::with_program;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Each spec of the fixture with the URLs it opens and the `goto` calls it
/// reaches whose URL is not readable.
const EXPECTED: &[(&str, &[&str], &[&str])] = &[
    // Page objects: only the methods the spec calls count.
    ("page-object-method", &["/settings"], &[]),
    ("page-object-without-navigation", &[], &[]),
    ("page-object-in-hook", &["/settings/billing"], &[]),
    ("page-object-in-spec", &["/cart"], &[]),
    ("page-object-private-members", &["/account"], &[]),
    ("page-object-base-method", &["/orders"], &[]),
    ("page-object-override", &["/orders/all"], &[]),
    ("page-object-super", &["/base"], &[]),
    ("page-object-nested", &["/settings/billing"], &[]),
    ("page-object-factory", &["/profile/edit"], &[]),
    (
        "page-object-computed-method",
        &["/settings", "/settings/billing"],
        &[],
    ),
    // The method is not known, so every method counts.
    (
        "page-object-unknown-method",
        &["/settings", "/settings/billing"],
        &[],
    ),
    (
        "page-object-passed-to-package",
        &["/settings", "/settings/billing"],
        &[],
    ),
    ("page-object-declared-type", &["/settings"], &[]),
    // Each instance keeps the path its constructor passed to a base class.
    ("path-in-base-class", &["/members"], &[]),
    ("path-in-nested-object", &["/invites/start"], &[]),
    ("path-of-one-instance", &["/terms"], &[]),
    ("path-of-recursive-class", &["/folder/child"], &[]),
    ("path-of-many-instances", &["/last"], &[]),
    ("path-in-module-variable", &["/current"], &[]),
    // The package can call every method of the created page, and can return that
    // page or one of its own.
    (
        "path-of-declared-type",
        &["/registered", "/registered/start"],
        &["pages/path-pages.ts:26"],
    ),
    // A function creates these objects, so they share its parameters.
    ("path-shared-by-mixin", &["/guide", "/tour"], &[]),
    ("path-shared-by-factory", &["/guide", "/tour"], &[]),
    // Fixtures: only the ones the test uses count, and automatic ones.
    ("fixture-page-object", &["/settings"], &[]),
    ("fixture-navigates", &["/inbox"], &[]),
    ("fixture-not-used", &[], &[]),
    ("fixture-automatic", &["/consent"], &[]),
    (
        "fixture-overrides-page",
        &["/account", "/consent", "/sign-in"],
        &[],
    ),
    ("fixture-in-spec", &["/archive"], &[]),
    // Helpers: only the functions the spec calls count.
    ("helper-one-of-many", &["/reports"], &[]),
    ("helper-namespace", &["/invoices"], &[]),
    ("helper-default-export", &["/dashboard"], &[]),
    ("helper-path-argument", &["/status"], &[]),
    ("helper-default-argument", &["/home"], &[]),
    ("helper-wraps-test", &["/login", "/vault"], &[]),
    ("helper-dynamic-import", &["/reports"], &[]),
    ("helper-commonjs", &["/legacy"], &[]),
    ("helper-imported-not-called", &[], &[]),
    ("helper-chosen-at-run-time", &["/invoices", "/reports"], &[]),
    // Constants.
    ("constant-in-spec", &["/about"], &[]),
    ("constant-imported", &["/help"], &[]),
    ("constant-object", &["/pricing"], &[]),
    ("constant-function", &["/team/ada"], &[]),
    ("constant-enum", &["/search"], &[]),
    ("constant-list", &["/privacy", "/team", "/terms"], &[]),
    (
        "constant-template",
        &["/help/install", "/help/upgrade"],
        &[],
    ),
    // The environment can replace the base URL, so the read is also a gap.
    (
        "constant-with-fallback",
        &["http://localhost:3000/changelog"],
        &["specs/constant-with-fallback.spec.ts:6"],
    ),
    // Code that Playwright skips, runs after the test, or may not reach.
    ("skipped-test", &[], &[]),
    ("teardown-hook", &[], &[]),
    ("after-return", &["/settings"], &[]),
    ("blank-page", &[], &[]),
    // Navigations without a readable URL.
    // A missing variable selects the default path of the helper.
    (
        "unread-environment",
        &["/home"],
        &["helpers/navigation.ts:12"],
    ),
    ("unread-relative", &[], &["specs/unread-relative.spec.ts:4"]),
    ("unread-host", &[], &["specs/unread-host.spec.ts:4"]),
    (
        "unread-package-constant",
        &[],
        &["specs/unread-package-constant.spec.ts:5"],
    ),
    ("unread-loop-key", &[], &["specs/unread-loop-key.spec.ts:6"]),
    ("unread-spread", &[], &["specs/unread-spread.spec.ts:6"]),
    (
        "unread-computed-object",
        &["/fixed", "/named"],
        &["specs/unread-computed-object.spec.ts:9"],
    ),
    // Less common syntax.
    ("helper-commonjs-members", &["/trash"], &[]),
    ("helper-export-equals", &["/admin/users"], &[]),
    ("helper-export-equals-default", &["/admin"], &[]),
    ("helper-side-effect-import", &["/consent"], &[]),
    ("helper-promise-callback", &["/invoices"], &[]),
    ("helper-bound", &["/reports", "/settings"], &[]),
    // The repository does not hold this code, so there is no call to report.
    ("helper-unknown-module", &[], &[]),
    ("page-object-accessor", &["/pricing"], &[]),
    ("page-object-getter", &["/menu"], &[]),
    (
        "page-object-object-values",
        &["/menu", "/pricing", "/team"],
        &[],
    ),
    ("page-object-literal", &["/docs", "/docs/guide"], &[]),
    ("page-object-class-expression", &["/billing"], &[]),
    ("page-object-package-base", &["/lobby"], &[]),
    (
        "page-object-union-type",
        &["/account", "/settings/billing"],
        &[],
    ),
    ("page-object-field-type", &["/account"], &[]),
    ("fixture-option", &["/start", "/start/fast"], &[]),
    ("fixture-from-package", &["/settings"], &[]),
    ("constant-assigned-later", &["/later", "/later/ci"], &[]),
    ("constant-added-later", &["/base", "/more", "/set"], &[]),
    (
        "constant-destructured",
        &["/first", "/pricing", "/third"],
        &[],
    ),
    (
        "constant-selected",
        &["/and", "/blog", "/comma", "/d", "/m", "/shop", "/two"],
        &[],
    ),
    ("constant-filtered-list", &["/also", "/visible"], &[]),
    // `${}` matches only a dynamic segment such as `[id]`.
    ("dynamic-segment", &["/team/${}"], &[]),
    ("recursive-values", &["/first", "/recursive"], &[]),
];

struct FixtureModules {
    files: BTreeMap<PathBuf, FileNavigation>,
}

impl FixtureModules {
    fn load(root: &Path) -> Self {
        let mut files = BTreeMap::new();
        for folder in std::fs::read_dir(root).expect("fixture folder") {
            for file in std::fs::read_dir(folder.expect("folder").path()).expect("files") {
                let path = file.expect("file").path();
                let source = std::fs::read_to_string(&path).expect("fixture source");
                let facts =
                    with_program(&path, &source, navigation::collect).expect("fixture parses");
                files.insert(path, facts);
            }
        }
        Self { files }
    }
}

impl NavigationModules for FixtureModules {
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        if !specifier.starts_with('.') {
            return None;
        }
        let target = importer.parent()?.join(specifier);
        ["ts", "js"]
            .iter()
            .map(|extension| target.with_extension(extension))
            .chain([target.join("index.ts")])
            .map(|path| no_mistakes_ts_analysis::ts_resolver::normalize_path(&path))
            .find(|path| self.files.contains_key(path))
    }

    fn facts(&self, path: &Path) -> Option<&FileNavigation> {
        self.files.get(path)
    }
}

#[test]
fn each_spec_opens_the_urls_of_the_code_it_uses() {
    let root = fixture_path(&["playwright", "navigation"]);
    let modules = FixtureModules::load(&root);
    let actual: BTreeMap<_, _> = modules
        .files
        .keys()
        .filter(|path| path.starts_with(root.join("specs")))
        .map(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            let found = navigation::evaluate(path, &modules);
            let unreadable = found
                .unreadable
                .iter()
                .map(|(file, line)| {
                    let file = file.strip_prefix(&root).unwrap().display();
                    format!("{file}:{line}")
                })
                .collect::<Vec<_>>();
            (
                name.trim_end_matches(".spec.ts").to_owned(),
                (found.urls.into_iter().collect::<Vec<_>>(), unreadable),
            )
        })
        .collect();
    let texts = |list: &[&str]| {
        list.iter()
            .map(|text| (*text).to_owned())
            .collect::<Vec<_>>()
    };
    let expected: BTreeMap<_, _> = EXPECTED
        .iter()
        .map(|(spec, urls, unreadable)| ((*spec).to_owned(), (texts(urls), texts(unreadable))))
        .collect();
    let wrong: Vec<_> = expected
        .iter()
        .filter(|(spec, expected)| actual.get(*spec) != Some(*expected))
        .map(|(spec, expected)| (spec, expected, actual.get(spec)))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(actual.len(), expected.len(), "every spec has a row");
}
