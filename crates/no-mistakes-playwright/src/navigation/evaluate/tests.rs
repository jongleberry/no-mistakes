use super::{Evaluator, FileNavigation, NavigationModules};
use crate::navigation::lower;
use no_mistakes_ts_facts::ast::with_program;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct MemoryModules {
    files: BTreeMap<PathBuf, Arc<FileNavigation>>,
}

impl MemoryModules {
    fn from_sources(entries: &[(&str, &str)]) -> Self {
        let mut files = BTreeMap::new();
        for (name, source) in entries {
            let path = PathBuf::from(name);
            let facts = with_program(&path, source, lower::collect).expect("test source parses");
            files.insert(path, Arc::new(facts));
        }
        Self { files }
    }
}

impl NavigationModules for MemoryModules {
    fn resolve(&self, specifier: &str, _importer: &Path) -> Option<PathBuf> {
        let candidate = PathBuf::from(format!("{specifier}.ts"));
        self.files.contains_key(&candidate).then_some(candidate)
    }

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        self.files.get(path).cloned()
    }

    fn is_unparsed(&self, _path: &Path) -> bool {
        false
    }
}

fn eval_with_state<'m>(
    modules: &'m MemoryModules,
    spec: &str,
) -> (Evaluator<'m>, super::Navigations) {
    let mut evaluator = Evaluator::new(modules);
    if evaluator.load(PathBuf::from(spec)).is_some() {
        evaluator.settle();
        evaluator.use_types = true;
        evaluator.settle_assumptions();
        evaluator.assume_unknown = true;
        evaluator.settle_assumptions();
    }
    let found = evaluator.navigations();
    (evaluator, found)
}

#[test]
fn large_object_property_lookup_skips_unused_keys_and_dense_tables() {
    let mut entries = String::new();
    for i in 0..100 {
        entries.push_str(&format!("  p{i}: '/page-{i}',\n"));
    }
    let routes_src = format!("export const ROUTES = {{\n{entries}}} as const;\n");
    let spec_src = "\
import { test } from '@playwright/test';
import { ROUTES } from 'routes';
test('opens 42', async ({ page }) => {
  await page.goto(ROUTES.p42);
});
";
    let modules = MemoryModules::from_sources(&[("routes.ts", &routes_src), ("spec.ts", spec_src)]);
    let (evaluator, found) = eval_with_state(&modules, "spec.ts");
    assert_eq!(found.urls, BTreeSet::from(["/page-42".to_string()]));
    let texts: BTreeSet<&str> = evaluator.texts.iter().map(|t| t.as_ref()).collect();
    assert!(texts.contains("p42"));
    assert!(texts.contains("/page-42"));
    for unused in ["p0", "p1", "p99"] {
        assert!(!texts.contains(unused), "interned unused key {unused}");
    }
    let routes_id = evaluator.file_ids[&PathBuf::from("routes.ts")].unwrap();
    let routes_file = &evaluator.files[routes_id as usize];
    assert!(routes_file.results.is_empty());
    assert!(routes_file.texts.is_empty());
}

#[test]
fn shared_page_object_and_fixtures_skip_unused_names() {
    let mut methods = String::new();
    let mut fixtures = String::new();
    for i in 0..12 {
        methods.push_str(&format!("  unusedMethod{i}() {{ return this.page; }}\n"));
        fixtures.push_str(&format!(
            "  unusedFix{i}: async ({{}}, use) => {{ await use('x'); }},\n"
        ));
    }
    let base_src = format!(
        "export class BasePage {{\n  constructor(private page: any) {{}}\n  open() {{ return this.page.goto('/settings'); }}\n{methods}}}\n"
    );
    let fixtures_src = format!(
        "import {{ test as base }} from '@playwright/test';\nimport {{ BasePage }} from 'base-page';\nexport const test = base.extend({{\n  activePage: async ({{ page }}, use) => {{ await use(new BasePage(page)); }},\n{fixtures}}});\n"
    );
    let spec_src = "\
import { test } from 'fixtures';
test('uses activePage', async ({ activePage }) => {
  await activePage.open();
});
";
    let modules = MemoryModules::from_sources(&[
        ("base-page.ts", &base_src),
        ("fixtures.ts", &fixtures_src),
        ("spec.ts", spec_src),
    ]);
    let (evaluator, found) = eval_with_state(&modules, "spec.ts");
    assert_eq!(found.urls, BTreeSet::from(["/settings".to_string()]));
    let texts: BTreeSet<&str> = evaluator.texts.iter().map(|t| t.as_ref()).collect();
    assert!(!texts.contains("unusedFix0"));
    assert!(!texts.contains("unusedFix11"));
    assert!(!texts.contains("unusedMethod0"));
    assert!(!texts.contains("unusedMethod11"));
}

#[test]
fn sorted_object_properties_preserve_getters_setters_spreads_and_computed() {
    let spec_src = "\
import { test } from '@playwright/test';
const extra = { fromSpread: '/spread', dup: '/from-spread' };
const key = 'dyn' + 'Key';
const routes = {
  ...extra,
  dup: '/named-dup',
  get getterUrl() { return '/getter'; },
  set target(value) { this.pageRef.goto(value); },
  [key]: '/computed',
  pageRef: null as any,
};
test('all object kinds', async ({ page }) => {
  routes.pageRef = page;
  routes.target = '/setter';
  await page.goto(routes.dup);
  await page.goto(routes.getterUrl);
  await page.goto(routes.fromSpread);
  await page.goto(routes.missing);
});
";
    let modules = MemoryModules::from_sources(&[("spec.ts", spec_src)]);
    let (_, found) = eval_with_state(&modules, "spec.ts");
    for expected in [
        "/setter",
        "/named-dup",
        "/from-spread",
        "/getter",
        "/spread",
        "/computed",
    ] {
        assert!(
            found.urls.contains(expected),
            "missing {expected} in {:?}",
            found.urls
        );
    }
}

#[test]
fn duplicate_commonjs_exports_sort_stably_preserving_source_order() {
    let source = "\
exports.z = '/z';
exports.dup = '/first';
module.exports.a = '/a';
module.exports.dup = '/second';
";
    let path = PathBuf::from("dups.js");
    let facts = with_program(&path, source, lower::collect).expect("source parses");
    let entries: Vec<(&str, &str)> = facts
        .exports
        .iter()
        .map(|&(name, expr)| {
            let value = match facts.expressions[expr as usize] {
                crate::navigation::ir::Expr::Text(text) => facts.text(text),
                _ => panic!("expected text export"),
            };
            (facts.text(name), value)
        })
        .collect();
    assert_eq!(
        entries,
        vec![
            ("a", "/a"),
            ("dup", "/first"),
            ("dup", "/second"),
            ("z", "/z"),
        ]
    );
}

#[test]
fn declared_optional_fields_keep_navigation_through_unresolved_writes() {
    let source = |name| {
        crate::test_support::fixture_source(&["playwright", "optional-field", "recall", name])
    };
    let settings = source("settings.ts");
    for name in [
        "assign.spec.ts",
        "assign-constructor.spec.ts",
        "destructure.spec.ts",
        "package.spec.ts",
        "declared.spec.ts",
        "constructor.spec.ts",
        "subclass.spec.ts",
        "coalesce.spec.ts",
    ] {
        let modules =
            MemoryModules::from_sources(&[(name, &source(name)), ("./settings.ts", &settings)]);
        let found = super::evaluate(Path::new(name), &modules);
        assert!(!found.limited, "{name}");
        assert_eq!(
            found.urls,
            BTreeSet::from(["/settings".to_string()]),
            "{name}"
        );
    }
}

#[test]
fn declared_optional_field_limits_distinct_functions_per_spec() {
    let source =
        |name| crate::test_support::fixture_source(&["playwright", "optional-field", name]);
    let modules = MemoryModules::from_sources(&[
        ("limit.spec.ts", &source("limit.spec.ts")),
        ("./tree.ts", &source("tree.ts")),
    ]);
    let (evaluator, found) = eval_with_state(&modules, "limit.spec.ts");
    assert_eq!(evaluator.reached.len(), super::FUNCTION_LIMIT);
    assert!(found.limited);
}
