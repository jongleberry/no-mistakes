use crate::navigation::{self, FileNavigation, NavigationModules};
use crate::test_support::fixture_path;
use no_mistakes_ts_facts::ast::with_program;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Each spec of the fixture with the URLs it opens, and the `goto` calls whose
/// URL is not readable or the files that do not parse.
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
    // A computed name does not hide the methods of the base class.
    ("page-object-computed-name-in-subclass", &["/settings"], &[]),
    ("page-object-default-path", &["/welcome"], &[]),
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
    ("fixture-automatic-in-spread", &["/consent"], &[]),
    (
        "fixture-option-in-spread",
        &["/start", "/start/shared"],
        &[],
    ),
    // The package can return the test object it receives, or functions that
    // pass its fixtures on.
    ("fixture-wrapped-by-package", &["/settings"], &[]),
    ("fixture-in-package-steps", &["/settings"], &[]),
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
    (
        "helper-rest-callbacks",
        &["/settings", "/settings/billing"],
        &[],
    ),
    (
        "helper-spread-callbacks",
        &["/after-spread", "/settings"],
        &[],
    ),
    ("helper-rest-paths", &["/one", "/two"], &[]),
    ("helper-does-not-parse", &[], &["helpers/broken.ts"]),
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
    (
        "constant-long-list",
        &[
            "/p/01", "/p/02", "/p/03", "/p/04", "/p/05", "/p/06", "/p/07", "/p/08", "/p/09",
            "/p/10", "/p/11", "/p/12", "/p/13", "/p/14", "/p/15", "/p/16", "/p/17", "/p/18",
            "/p/19", "/p/20", "/p/21", "/p/22", "/p/23", "/p/24", "/p/25", "/p/26", "/p/27",
            "/p/28", "/p/29", "/p/30", "/p/31", "/p/32", "/p/33", "/p/34", "/p/35", "/p/36",
            "/p/37", "/p/38", "/p/39", "/p/40", "/p/41", "/p/42", "/p/43", "/p/44", "/p/45",
            "/p/46", "/p/47", "/p/48", "/p/49", "/p/50", "/p/51", "/p/52", "/p/53", "/p/54",
            "/p/55", "/p/56", "/p/57", "/p/58", "/p/59", "/p/60", "/p/61", "/p/62", "/p/63",
            "/p/64", "/p/65", "/p/66", "/p/67", "/p/68", "/p/69", "/p/70",
        ],
        &[],
    ),
    ("constant-destructured-by-name", &["/news", "/shop"], &[]),
    (
        "constant-destructured-rest",
        &["/faq", "/first", "/second"],
        &[],
    ),
    // The environment can replace the base URL, so the read is also a gap.
    (
        "constant-with-fallback",
        &["http://localhost:3000/changelog"],
        &["specs/constant-with-fallback.spec.ts:6"],
    ),
    // A choice between two values. The right side of `||` and `??` always counts.
    ("choice-or-empty", &["/settings/general"], &[]),
    (
        "choice-or-given",
        &["/settings/billing", "/settings/general"],
        &[],
    ),
    ("choice-and-then-or", &["/admin", "/home"], &[]),
    ("choice-and-then-nullish", &["/home", "/preview"], &[]),
    ("choice-and-in-path", &["/help", "/help/"], &[]),
    ("choice-and-spread", &["/narrow", "/wide"], &[]),
    ("choice-and-default", &["/list", "/list/short"], &[]),
    ("choice-nullish-empty", &["/docs", "/docs/all"], &[]),
    ("choice-nullish-optional", &["/chosen", "/options"], &[]),
    ("choice-nullish-set-later", &["/first", "/next"], &[]),
    ("choice-assigned", &["/remembered", "/used"], &[]),
    // A write runs the setter of that name.
    ("setter-inherited", &["/orders", "/orders/one"], &[]),
    ("setter-with-getter", &["/orders", "/orders/two"], &[]),
    ("setter-not-used", &["/orders"], &[]),
    (
        "setter-unknown-value",
        &["/orders", "/orders/${}", "/orders/last"],
        &[],
    ),
    ("setter-static", &["/regions", "/regions/north"], &[]),
    ("setter-object", &["/areas", "/areas/east"], &[]),
    // The key is not read, so the write can also replace `path` itself.
    (
        "setter-computed",
        &["/orders", "/orders/three", "three"],
        &[],
    ),
    // Code that Playwright skips, runs after the test, or may not reach.
    ("skipped-test", &[], &[]),
    ("teardown-hook", &[], &[]),
    ("after-return", &["/settings"], &[]),
    ("blank-page", &[], &[]),
    ("not-a-navigation", &[], &[]),
    // A readable path that needs the discovering project's base.
    ("unread-relative", &["./settings"], &[]),
    // Navigations without a readable URL.
    // A missing variable selects the default path of the helper.
    (
        "unread-environment",
        &["/home"],
        &["helpers/navigation.ts:12"],
    ),
    ("unread-host", &[], &["specs/unread-host.spec.ts:4"]),
    (
        "unread-package-constant",
        &[],
        &["specs/unread-package-constant.spec.ts:5"],
    ),
    ("unread-loop-key", &[], &["specs/unread-loop-key.spec.ts:6"]),
    // Other code sets these, so no value is found in them.
    (
        "unread-assigned-object",
        &[],
        &["specs/unread-assigned-object.spec.ts:7"],
    ),
    (
        "unread-declared-constant",
        &[],
        &["specs/unread-declared-constant.spec.ts:6"],
    ),
    (
        "unread-spread",
        &["/spread"],
        &["specs/unread-spread.spec.ts:6"],
    ),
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
    ("helper-commonjs-unsorted-first", &["/zebra"], &[]),
    ("helper-commonjs-unsorted-second", &["/alpha"], &[]),
    ("helper-mixed-esm-commonjs", &["/mixed-zebra"], &[]),
    ("helper-mixed-esm-commonjs-write", &["/mixed-alpha"], &[]),
    ("constant-namespace-unsorted-zebra", &["/ns-zebra"], &[]),
    ("constant-namespace-unsorted-alpha", &["/ns-alpha"], &[]),
];

struct FixtureModules {
    /// `None` for a file that does not parse.
    files: BTreeMap<PathBuf, Option<Arc<FileNavigation>>>,
}

impl FixtureModules {
    fn load(root: &Path) -> Self {
        let mut files = BTreeMap::new();
        for folder in std::fs::read_dir(root).expect("fixture folder") {
            for file in std::fs::read_dir(folder.expect("folder").path()).expect("files") {
                let path = file.expect("file").path();
                let source = std::fs::read_to_string(&path).expect("fixture source");
                let facts = with_program(&path, &source, navigation::collect)
                    .ok()
                    .map(Arc::new);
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

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        self.files.get(path)?.as_ref().map(Arc::clone)
    }

    fn is_unparsed(&self, path: &Path) -> bool {
        self.files.get(path).is_some_and(Option::is_none)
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
            let relative = |file: &Path| {
                let file = file.strip_prefix(&root).unwrap();
                file.display().to_string()
            };
            let calls = found.unreadable.iter();
            let calls = calls.map(|(file, line)| format!("{}:{line}", relative(file)));
            let unparsed = found.unparsed.iter().map(|file| relative(file));
            let unreadable = calls.chain(unparsed).collect::<Vec<_>>();
            (
                name.trim_end_matches(".spec.ts").to_owned(),
                (
                    found
                        .urls
                        .into_iter()
                        .chain(found.relative.into_iter().map(|(url, _, _)| url))
                        .collect::<Vec<_>>(),
                    unreadable,
                ),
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

struct CountingModules<'a> {
    inner: &'a FixtureModules,
    facts_calls: std::sync::atomic::AtomicUsize,
}

impl NavigationModules for CountingModules<'_> {
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        self.inner.resolve(specifier, importer)
    }

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        self.facts_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.inner.facts(path)
    }

    fn is_unparsed(&self, path: &Path) -> bool {
        self.inner.is_unparsed(path)
    }
}

#[test]
fn shared_bases_match_independent_evaluation_and_reuse_modules() {
    use std::sync::atomic::Ordering;
    let root = fixture_path(&["playwright", "navigation"]);
    let modules = FixtureModules::load(&root);
    let specs: Vec<_> = modules
        .files
        .keys()
        .filter(|path| path.starts_with(root.join("specs")))
        .map(PathBuf::as_path)
        .collect();
    let fresh_modules = CountingModules {
        inner: &modules,
        facts_calls: 0.into(),
    };
    let expected: Vec<_> = specs
        .iter()
        .map(|spec| navigation::evaluate(spec, &fresh_modules))
        .collect();
    let fresh_facts = fresh_modules.facts_calls.load(Ordering::Relaxed);

    let shared_modules = CountingModules {
        inner: &modules,
        facts_calls: 0.into(),
    };
    let bases = navigation::prepare_shared_bases(&specs, &shared_modules);
    let eval_modules = CountingModules {
        inner: &modules,
        facts_calls: 0.into(),
    };
    let actual: Vec<_> = specs
        .iter()
        .map(|spec| navigation::evaluate_with_bases(spec, &eval_modules, &bases))
        .collect();
    let eval_facts = eval_modules.facts_calls.load(Ordering::Relaxed);

    for (spec, (got, want)) in specs.iter().zip(actual.iter().zip(expected.iter())) {
        assert_eq!(got, want, "mismatch for {}", spec.display());
    }
    assert!(
        eval_facts < fresh_facts,
        "expected shared bases to reduce module loads ({eval_facts} < {fresh_facts})"
    );
}

#[test]
fn nested_star_export_barrel_before_each_matches_single_spec() {
    let root = no_mistakes_ts_analysis::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects-nested-barrel/e2e"),
    );
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(&root).expect("nested barrel fixture") {
        let path =
            no_mistakes_ts_analysis::ts_resolver::normalize_path(&entry.expect("entry").path());
        if path.extension().and_then(|ext| ext.to_str()) == Some("ts") {
            let source = std::fs::read_to_string(&path).expect("fixture source");
            let facts = with_program(&path, &source, navigation::collect)
                .ok()
                .map(Arc::new);
            files.insert(path, facts);
        }
    }
    let modules = FixtureModules { files };
    for spec in ["a.spec.ts", "b.spec.ts"] {
        let found = navigation::evaluate(&root.join(spec), &modules);
        let urls: Vec<_> = found.urls.iter().map(String::as_str).collect();
        assert_eq!(urls, ["/setup", "/used"], "{spec}");
        assert!(
            found.unreadable.is_empty(),
            "{spec}: {:?}",
            found.unreadable
        );
        assert!(found.unparsed.is_empty(), "{spec}: {:?}", found.unparsed);
    }
}
