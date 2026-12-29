use super::{reachable_importers, FileIdMap, PlaywrightModuleResolution};
use crate::codebase::check_facts::{tests::collect_file_facts, CheckFactPlan, PlaywrightTestFacts};
use crate::codebase::ts_resolver::normalize_path;
use std::path::Path;
use std::sync::Arc;

#[test]
fn fixture_writes_expand_only_reachable_modules_once_and_keep_both_importers() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-option-helper/fixture"),
    );
    let specs = ["specs/first.spec.ts", "specs/second.spec.ts"];
    let support = ["shared.ts", "call.ts", "patch.ts", "options.ts"];
    let unrelated = ["isolated.ts", "unrelated.ts"];
    let plan = CheckFactPlan {
        imports: true,
        ..CheckFactPlan::default()
    };
    let files = FileIdMap::from_entries(specs.into_iter().chain(support).chain(unrelated).map(
        |name| {
            let path = root.join(name);
            let mut facts = collect_file_facts(&root, &path, &plan, None).expect("saved module");
            if specs.contains(&name) {
                facts.playwright = Some(PlaywrightTestFacts::empty());
            }
            (path, facts)
        },
    ));
    let resolver = PlaywrightModuleResolution::new(
        Arc::default(),
        Arc::default(),
        Arc::new(files.keys().cloned().collect()),
    );
    let mut expanded = Vec::new();
    let importers = reachable_importers(&files, &resolver, |path| expanded.push(path.clone()));
    let mut expected: Vec<_> = specs
        .into_iter()
        .chain(support)
        .map(|name| root.join(name))
        .collect();
    expected.sort();
    expanded.sort();
    assert_eq!(expanded, expected);
    let shared = root.join("shared.ts");
    let mut parents = importers[&shared].clone();
    parents.sort();
    assert_eq!(
        parents.into_iter().cloned().collect::<Vec<_>>(),
        specs.map(|name| root.join(name))
    );
}
