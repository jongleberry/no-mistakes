use super::{
    messages::{ClassifiedFinding, FindingKind},
    Application, Check, Direction, Language, Path,
};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
pub(super) use no_mistakes_rules_testing::test_correspondence::baseline_audit::{
    AuditPaths, EXISTING_SOURCE, MANIFEST, SOURCE_LOCATION, SUBJECT, TEST_LOCATION,
};
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};

pub(super) fn classify(analysis: &Application<'_>, raw: &[ClassifiedFinding]) -> AuditPaths {
    let mut subject_only_failures = FxHashMap::default();
    for entry in raw
        .iter()
        .filter(|entry| entry.finding.target.as_deref() == Some("unanalyzable"))
    {
        let subject_only = entry.kind == FindingKind::SubjectParseFailure;
        *subject_only_failures
            .entry(entry.finding.file.as_str())
            .or_insert(true) &= subject_only;
    }
    let failed_crates: FxHashSet<_> = if analysis.layout.options.language == Language::Rust {
        analysis
            .graph
            .rust_test_facts
            .failed_manifests
            .iter()
            .filter_map(|manifest| manifest.parent())
            .collect()
    } else {
        FxHashSet::default()
    };
    let mut audit = AuditPaths::default();
    let options = analysis.layout.options;
    let mut coverage = EXISTING_SOURCE;
    if options.checks(Check::Subject) {
        coverage |= SUBJECT;
    }
    if options.checks(Check::Location) {
        if options.direction != Direction::SourceToTest {
            coverage |= TEST_LOCATION;
        }
        if options.direction != Direction::TestToSource {
            coverage |= SOURCE_LOCATION;
        }
    }
    let mut manifests = FxHashSet::default();
    for &file in &analysis.inventory {
        let display = relative_slash_path(analysis.root, file);
        let package = analysis.package(file);
        if analysis.layout.options.language == Language::Rust {
            let prepared = &analysis.graph.rust_test_facts.parsed_manifest_dirs;
            manifests.extend(
                file.ancestors()
                    .chain(package)
                    .filter(|dir| prepared.contains(*dir)),
            );
        }
        let subject_only_failure = subject_only_failures.get(display.as_str()).copied();
        if package.is_none()
            || subject_only_failure == Some(false)
            || below_failed_manifest(file, package, &failed_crates)
        {
            audit.uncertain.insert(display);
        } else {
            let completed = if subject_only_failure.is_some() {
                coverage & (TEST_LOCATION | SOURCE_LOCATION)
            } else {
                coverage
            };
            audit.coverage.insert(display, completed);
        }
    }
    for directory in manifests {
        let manifest = relative_slash_path(analysis.root, &directory.join("Cargo.toml"));
        audit.coverage.insert(manifest, MANIFEST);
    }
    audit
}

fn below_failed_manifest(
    file: &Path,
    package: Option<&Path>,
    failed_crates: &FxHashSet<&Path>,
) -> bool {
    !failed_crates.is_empty()
        && file
            .ancestors()
            .take_while(|ancestor| Some(*ancestor) != package)
            .any(|ancestor| failed_crates.contains(ancestor))
}
