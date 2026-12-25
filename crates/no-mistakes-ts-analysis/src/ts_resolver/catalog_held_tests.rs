use super::*;
use TsConfigDiagnosticKind::{InvalidConfig, InvalidExtends, InvalidReference};

const SHARED_BASE: Problem = (InvalidExtends, "shared/tsconfig.base.json");
const FEATURE_REFERENCE: Problem = (InvalidReference, "feature/tsconfig.json");
const LIB: Problem = (InvalidConfig, "lib/tsconfig.json");
const TOOLS: Problem = (InvalidConfig, "tools/tsconfig.build.json");

pub(super) fn fixture(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery")
            .join(name),
    )
}

pub(super) fn files_below(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_below(&path));
        } else {
            files.push(path);
        }
    }
    files.sort();
    files
}

pub(super) fn covering(root: &Path, packages: &[&str]) -> TsConfigCatalog {
    let mut roots = vec![root.to_path_buf()];
    roots.extend(packages.iter().map(|package| root.join(package)));
    TsConfigCatalog::from_visible_covering(root, &roots, &files_below(root))
}

/// The problems a report on `file` names, with the config that decides it.
pub(super) fn read(
    catalog: &TsConfigCatalog,
    root: &Path,
    file: &str,
) -> (Option<String>, Vec<(TsConfigDiagnosticKind, String)>) {
    let relative = |path: &Path| path.strip_prefix(root).unwrap().display().to_string();
    let file = root.join(file);
    let ((), found) = catalog.isolate_runtime_diagnostics(|| {
        catalog.record_held_configs([file.as_path()]);
        catalog.provenance_for(&file);
    });
    let mut problems = catalog.request_diagnostics();
    problems.extend(found);
    (
        catalog
            .provenance_for(&file)
            .config
            .as_deref()
            .map(relative),
        problems
            .iter()
            .map(|row| {
                (
                    row.kind,
                    row.config.as_deref().map(relative).unwrap_or_default(),
                )
            })
            .collect(),
    )
}

/// A diagnostic kind and the config it names, if it names one.
pub(super) type Problem = (TsConfigDiagnosticKind, &'static str);
type Case = (&'static str, Option<&'static str>, &'static [Problem]);

pub(super) fn assert_cases(name: &str, packages: &[&str], cases: &[Case]) {
    let root = fixture(name);
    let catalog = covering(&root, packages);
    for (file, config, problems) in cases {
        let expected = problems
            .iter()
            .map(|(kind, config)| (*kind, (*config).to_string()))
            .collect::<Vec<_>>();
        assert_eq!(
            read(&catalog, &root, file),
            (config.map(str::to_string), expected),
            "{name}: {file}"
        );
    }
}

#[test]
fn a_scanned_package_extends_is_reported_only_where_it_decides() {
    assert_cases(
        "scan-package-extends",
        &[],
        &[
            ("src/entry.ts", Some("tsconfig.json"), &[]),
            // It still owns its files: only the options of the missing base are lost.
            (
                "feature/importer.ts",
                Some("feature/tsconfig.json"),
                &[(InvalidExtends, "feature/tsconfig.json")],
            ),
            // Two configs share one broken base, which loads only once.
            ("a/value.ts", Some("a/tsconfig.json"), &[SHARED_BASE]),
            ("b/value.ts", Some("b/tsconfig.json"), &[SHARED_BASE]),
            // A referenced config decides a file outside its own folder.
            (
                "lib/value.ts",
                Some("c/tsconfig.lib.json"),
                &[(InvalidExtends, "c/tsconfig.lib.json")],
            ),
        ],
    );
}

#[test]
fn a_scanned_invalid_reference_is_reported_only_in_its_folder() {
    assert_cases(
        "scan-invalid-reference",
        &[],
        &[
            ("src/entry.ts", Some("tsconfig.json"), &[]),
            // One reference is missing and one is outside the analysis root.
            (
                "feature/importer.ts",
                Some("feature/tsconfig.json"),
                &[FEATURE_REFERENCE, FEATURE_REFERENCE],
            ),
        ],
    );

    let root = fixture("scan-reference-root-sibling");
    let mut visible = files_below(&root);
    visible.retain(|path| !path.ends_with("tsconfig.shared.json"));
    let hidden = TsConfigCatalog::from_visible_covering(&root, &[], &visible);
    assert_eq!(read(&hidden, &root, "src/entry.ts").1, []);
    assert_eq!(
        read(&hidden, &root, "feature/value.ts").1,
        [(InvalidReference, "feature/tsconfig.json".to_string())]
    );
}

#[test]
fn a_broken_config_behind_a_scanned_reference_blocks_nothing() {
    assert_cases(
        "scan-broken-reference",
        &[],
        &[
            ("src/entry.ts", Some("tsconfig.json"), &[]),
            ("lib/importer.ts", Some("tsconfig.json"), &[LIB]),
            ("tools/importer.ts", Some("tsconfig.json"), &[TOOLS]),
            (
                "feature/importer.ts",
                Some("feature/tsconfig.json"),
                &[LIB, TOOLS],
            ),
        ],
    );
}

#[test]
fn a_scanned_config_that_a_root_reaches_reports_like_the_legacy_catalog() {
    let root = fixture("scan-rooted-overlap");
    let catalog = covering(&root, &[]);
    assert_eq!(
        read(&catalog, &root, "src/entry.ts").1,
        [
            (InvalidExtends, "base/tsconfig.json".to_string()),
            (InvalidReference, "feature/tsconfig.json".to_string()),
        ]
    );
    let legacy = TsConfigCatalog::from_visible(&root, &[], &files_below(&root));
    assert_eq!(catalog.request_diagnostics(), legacy.diagnostics());
}

#[test]
fn a_scanned_reference_does_not_compete_with_the_root_config() {
    assert_cases(
        "scan-reference-root-sibling",
        &[],
        &[
            ("src/entry.ts", Some("tsconfig.json"), &[]),
            ("feature/value.ts", Some("feature/tsconfig.json"), &[]),
        ],
    );
}
