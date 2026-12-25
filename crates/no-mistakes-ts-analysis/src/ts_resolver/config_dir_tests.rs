//! `${configDir}` is the folder of the config that is loaded as a project, also
//! in a value that one of its bases holds.
use super::*;

fn saved(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig")
            .join(name),
    )
}

/// `(importer, specifier, expected file)`, all relative to the fixture.
type Case = (&'static str, &'static str, &'static str);

fn assert_automatic(name: &str, project_dirs: &[&str], files: &[&str], cases: &[Case]) {
    let root = saved(name);
    let roots: Vec<_> = project_dirs.iter().map(|dir| root.join(dir)).collect();
    let visible: Vec<_> = files.iter().map(|file| root.join(file)).collect();
    let catalog = TsConfigCatalog::from_visible(&root, &roots, &visible);
    assert_resolves(name, &catalog, visible, cases);
}

fn assert_resolves(name: &str, catalog: &TsConfigCatalog, visible: Vec<PathBuf>, cases: &[Case]) {
    let root = saved(name);
    let visible = visible.into_iter().collect::<crate::fx::PathSet>();
    let resolver = ScopedImportResolver::new(catalog, &visible);
    for (importer, specifier, expected) in cases {
        assert_eq!(
            resolver.resolve(specifier, &root.join(importer)),
            Some(root.join(expected)),
            "{name}: {specifier} from {importer}"
        );
    }
}

#[test]
fn automatic_configs_expand_config_dir_for_the_project_that_is_loaded() {
    assert_automatic(
        "config-dir-shared-base",
        &["apps/one", "apps/two", "apps/own"],
        &[
            "apps/one/tsconfig.json",
            "apps/two/tsconfig.json",
            "apps/own/tsconfig.json",
            "config/base.json",
            "config/rel/r.ts",
            "apps/one/src/a.ts",
            "apps/two/src/a.ts",
            "apps/own/src/a.ts",
        ],
        &[
            ("apps/one/src/main.ts", "@x/a", "apps/one/src/a.ts"),
            ("apps/two/src/main.ts", "@x/a", "apps/two/src/a.ts"),
            ("apps/own/src/main.ts", "@x/a", "apps/own/src/a.ts"),
            ("apps/one/src/main.ts", "@rel/r", "config/rel/r.ts"),
        ],
    );
    // Inherited values with the placeholder give the web project `shared/`
    // (`include`) and one file of `listed/` (`files`). Its `exclude` leaves
    // `shared/generated` to the root, and its `outDir` leaves `shared/built`.
    assert_automatic(
        "config-dir-ownership",
        &["", "apps/web"],
        &[
            "tsconfig.json",
            "apps/web/tsconfig.json",
            "config/base.json",
            "apps/web/src/a.ts",
            "fallback/a.ts",
        ],
        &[
            ("apps/web/src/main.ts", "@x/a", "apps/web/src/a.ts"),
            ("shared/main.ts", "@x/a", "apps/web/src/a.ts"),
            ("shared/generated/output.ts", "@x/a", "fallback/a.ts"),
            ("shared/built/output.ts", "@x/a", "fallback/a.ts"),
            ("listed/entry.ts", "@x/a", "apps/web/src/a.ts"),
            ("listed/other.ts", "@x/a", "fallback/a.ts"),
        ],
    );
    assert_automatic(
        "config-dir-entry-and-base",
        &["pkg", "pkg/child"],
        &[
            "pkg/tsconfig.json",
            "pkg/child/tsconfig.json",
            "pkg/src/a.ts",
            "pkg/child/src/a.ts",
        ],
        &[
            ("pkg/src/main.ts", "@x/a", "pkg/src/a.ts"),
            ("pkg/child/src/main.ts", "@x/a", "pkg/child/src/a.ts"),
        ],
    );
}

/// A folder that is no workspace package gets its config from the covering
/// catalog, which dependency traversal and test planning use.
#[test]
fn a_nested_config_covers_its_folder_with_an_inherited_config_dir() {
    let name = "config-dir-covering";
    let root = saved(name);
    let visible: Vec<_> = [
        "tsconfig.json",
        "tools/gen/tsconfig.json",
        "tools/plain/tsconfig.json",
        "config/base.json",
        "fallback/a.ts",
        "tools/gen/src/a.ts",
        "tools/plain/src/a.ts",
    ]
    .iter()
    .map(|file| root.join(file))
    .collect();
    let catalog = TsConfigCatalog::from_visible_covering(&root, &[], &visible);
    assert_resolves(
        name,
        &catalog,
        visible,
        &[
            ("tools/gen/src/main.ts", "@x/a", "tools/gen/src/a.ts"),
            // Outside the inherited `include`, so the root config covers it.
            ("tools/gen/scripts/run.ts", "@x/a", "fallback/a.ts"),
            ("tools/plain/src/main.ts", "@x/a", "tools/plain/src/a.ts"),
            ("tools/plain/scripts/run.ts", "@x/a", "fallback/a.ts"),
        ],
    );
}

#[test]
fn one_config_loaded_as_entry_and_as_base_keeps_both_results_in_either_order() {
    let root = saved("config-dir-entry-and-base");
    let entry = root.join("pkg/tsconfig.json");
    let child = root.join("pkg/child/tsconfig.json");
    for order in [[&entry, &child], [&child, &entry]] {
        let mut builder = CatalogBuilder::new(&root, &[], &[], None, None);
        for path in order.into_iter().chain(order) {
            let paths = builder.load_effective(path).unwrap().tsconfig().paths;
            let folder = path.parent().unwrap().display();
            assert_eq!(paths[0].1, [format!("{folder}/src/*")]);
        }
    }
}

#[test]
fn an_explicit_config_expands_config_dir_with_its_own_folder() {
    let cases: &[(&str, &str, &str, &str, &str)] = &[
        (
            "config-dir-shared-base",
            "apps/one",
            "src/main.ts",
            "@x/a",
            "apps/one/src/a.ts",
        ),
        (
            "config-dir-shared-base",
            "apps/two",
            "src/main.ts",
            "@x/a",
            "apps/two/src/a.ts",
        ),
        (
            "config-dir-shared-base",
            "apps/own",
            "src/main.ts",
            "@x/a",
            "apps/own/src/a.ts",
        ),
        (
            "config-dir-shared-base",
            "apps/one",
            "src/main.ts",
            "@rel/r",
            "config/rel/r.ts",
        ),
        (
            "config-dir-ownership",
            "apps/web",
            "src/main.ts",
            "@x/a",
            "apps/web/src/a.ts",
        ),
        (
            "config-dir-entry-and-base",
            "pkg",
            "src/main.ts",
            "@x/a",
            "pkg/src/a.ts",
        ),
        (
            "config-dir-entry-and-base",
            "pkg/child",
            "src/main.ts",
            "@x/a",
            "pkg/child/src/a.ts",
        ),
    ];
    for (name, project, importer, specifier, expected) in cases {
        let root = saved(name);
        let project = root.join(project);
        let tsconfig = load_tsconfig(&project.join("tsconfig.json")).unwrap();
        assert_eq!(
            resolve_import(specifier, &project.join(importer), &tsconfig),
            Some(root.join(expected)),
            "{name}: {specifier} from {}",
            project.display()
        );
    }
}

#[test]
fn paths_for_rule_messages_keep_the_placeholder_as_written() {
    let root = saved("config-dir-shared-base");
    let (tsconfig, _, _) =
        load_tsconfig_with_path_locations(&root.join("apps/one/tsconfig.json")).unwrap();
    assert_eq!(tsconfig.paths[0].1, ["${configDir}/src/*"]);
}
