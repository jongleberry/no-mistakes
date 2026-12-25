use super::SharedModules;
use crate::navigation::{self, FileNavigation, NavigationModules};
use no_mistakes_ts_facts::ast::with_program;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

struct MemoryModules {
    files: BTreeMap<PathBuf, Arc<FileNavigation>>,
    statics: BTreeMap<PathBuf, navigation::StaticModuleExports>,
    facts_requested: Mutex<Vec<PathBuf>>,
}

impl MemoryModules {
    fn from_sources(sources: &[(&str, &str)], statics: &[(&str, &[&str], &[&str])]) -> Self {
        let root = Path::new("/mem");
        let files = sources
            .iter()
            .map(|(rel, src)| {
                let path = root.join(rel);
                let facts = with_program(&path, src, navigation::collect).expect("parse");
                (path, Arc::new(facts))
            })
            .collect();
        let statics = statics
            .iter()
            .map(|(rel, names, stars)| {
                (
                    root.join(rel),
                    navigation::StaticModuleExports {
                        names: names.iter().map(|n| (*n).to_owned()).collect(),
                        star_exports: stars.iter().map(|s| (*s).to_owned()).collect(),
                        is_inert: true,
                    },
                )
            })
            .collect();
        Self {
            files,
            statics,
            facts_requested: Mutex::new(Vec::new()),
        }
    }
}

impl NavigationModules for MemoryModules {
    fn resolve(&self, specifier: &str, importer: &Path) -> Option<PathBuf> {
        let path = no_mistakes_ts_analysis::ts_resolver::normalize_path(
            &importer.parent()?.join(specifier),
        );
        self.files.contains_key(&path).then_some(path)
    }

    fn facts(&self, path: &Path) -> Option<Arc<FileNavigation>> {
        self.facts_requested
            .lock()
            .unwrap()
            .push(path.to_path_buf());
        self.files.get(path).cloned()
    }

    fn is_unparsed(&self, _path: &Path) -> bool {
        false
    }

    fn static_exports(&self, path: &Path) -> Option<navigation::StaticModuleExports> {
        self.statics.get(path).cloned()
    }
}

#[test]
fn static_exports_avoids_facts_for_unused_star_export_target() {
    let sources = [
        (
            "a.spec.ts",
            "import { used } from './barrel.ts'; used(page);",
        ),
        (
            "b.spec.ts",
            "import { used } from './barrel.ts'; used(page);",
        ),
        (
            "barrel.ts",
            "export * from './used.ts';\nexport * from './unused.ts';",
        ),
        (
            "used.ts",
            "export function used(page: any) { return page.goto('/used'); }",
        ),
        (
            "unused.ts",
            "export function unused(page: any) { return page.goto('/unused'); }",
        ),
    ];
    let statics = [
        ("used.ts", &["used"][..], &[][..]),
        ("unused.ts", &["unused"][..], &[][..]),
    ];
    let single = MemoryModules::from_sources(&sources, &statics);
    let specs = vec![
        PathBuf::from("/mem/a.spec.ts"),
        PathBuf::from("/mem/b.spec.ts"),
    ];
    let expected: Vec<_> = specs
        .iter()
        .map(|s| navigation::evaluate(s, &single))
        .collect();

    let batch = MemoryModules::from_sources(&sources, &statics);
    let actual = navigation::evaluate_specs(&specs, &batch);
    assert_eq!(actual, expected);
    assert!(actual[0].urls.contains("/used"));
    let requested = batch.facts_requested.lock().unwrap();
    assert!(
        !requested.contains(&PathBuf::from("/mem/unused.ts")),
        "unused star-export target should not be parsed: {requested:?}"
    );
}

#[test]
fn cyclic_star_exports_terminate_and_match_single_spec_evaluation() {
    let sources = [
        ("a.spec.ts", "import { go } from './cycle-a.ts'; go(page);"),
        ("b.spec.ts", "import { go } from './cycle-b.ts'; go(page);"),
        (
            "cycle-a.ts",
            "export * from './cycle-b.ts';\nexport function go(page: any) { return page.goto('/a'); }",
        ),
        ("cycle-b.ts", "export * from './cycle-a.ts';"),
    ];
    let specs = vec![
        PathBuf::from("/mem/a.spec.ts"),
        PathBuf::from("/mem/b.spec.ts"),
    ];
    let single = MemoryModules::from_sources(&sources, &[]);
    let expected: Vec<_> = specs
        .iter()
        .map(|s| navigation::evaluate(s, &single))
        .collect();
    let batch = MemoryModules::from_sources(&sources, &[]);
    let actual = navigation::evaluate_specs(&specs, &batch);
    assert_eq!(actual, expected);
    assert!(actual[0].urls.contains("/a"));
    assert!(actual[1].urls.contains("/a"));
}

#[test]
fn unresolved_star_export_preserves_unreadable_warning_across_multiple_specs() {
    let sources = [
        (
            "kit.spec.ts",
            "import { url, P } from './kit/index.ts';\nnew P(page).open(url || '/kit');",
        ),
        ("other.spec.ts", "page.goto('/other');"),
        (
            "kit/index.ts",
            "export * from '@acme/kit';\nexport * from './page.ts';",
        ),
        (
            "kit/page.ts",
            "export class P { constructor(readonly page: any) {} async open(to: any) { await this.page.goto(to); } }",
        ),
    ];
    let specs = vec![
        PathBuf::from("/mem/kit.spec.ts"),
        PathBuf::from("/mem/other.spec.ts"),
    ];
    let single = MemoryModules::from_sources(&sources, &[]);
    let expected = navigation::evaluate(&specs[0], &single);

    let batch = MemoryModules::from_sources(&sources, &[]);
    let shared = SharedModules::new(&batch, specs.iter().cloned().collect());
    let barrel = Path::new("/mem/kit/index.ts");
    let barrel_facts = batch.facts(barrel).unwrap();
    let index = shared.star_export_index(barrel, &barrel_facts).unwrap();
    assert!(index.should_visit(0, "url"));

    let actual = navigation::evaluate_specs(&specs, &batch);
    assert_eq!(actual[0], expected);
    assert!(
        actual[0]
            .unreadable
            .iter()
            .any(|(file, _)| file == Path::new("/mem/kit/page.ts")),
        "expected unreadable warning for kit/page.ts, got {:?}",
        actual[0].unreadable
    );
}

#[test]
fn nested_unresolved_star_export_preserves_unreadable_warning() {
    let sources = [
        (
            "kit.spec.ts",
            "import { url, P } from './kit/outer.ts';\nnew P(page).open(url || '/kit');",
        ),
        ("other.spec.ts", "page.goto('/other');"),
        ("kit/outer.ts", "export * from './inner.ts';"),
        (
            "kit/inner.ts",
            "export * from '@acme/kit';\nexport * from './page.ts';",
        ),
        (
            "kit/page.ts",
            "export class P { constructor(readonly page: any) {} async open(to: any) { await this.page.goto(to); } }",
        ),
    ];
    let specs = vec![
        PathBuf::from("/mem/kit.spec.ts"),
        PathBuf::from("/mem/other.spec.ts"),
    ];
    let single = MemoryModules::from_sources(&sources, &[]);
    let expected = navigation::evaluate(&specs[0], &single);

    let batch = MemoryModules::from_sources(&sources, &[]);
    let actual = navigation::evaluate_specs(&specs, &batch);
    assert_eq!(actual[0], expected);
    assert!(
        actual[0]
            .unreadable
            .iter()
            .any(|(file, _)| file == Path::new("/mem/kit/page.ts")),
        "expected unreadable warning for kit/page.ts, got {:?}",
        actual[0].unreadable
    );
}
