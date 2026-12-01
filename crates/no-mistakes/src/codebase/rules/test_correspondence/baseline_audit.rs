use super::{Application, Check, Direction, Language, Path, RuleFinding};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::{FxHashMap, FxHashSet};

pub(super) const SUBJECT: u8 = 1;
pub(super) const TEST_LOCATION: u8 = 2;
pub(super) const SOURCE_LOCATION: u8 = 4;
pub(super) const MANIFEST: u8 = 8;
pub(super) const EXISTING_SOURCE: u8 = 16;

#[derive(Default)]
pub(super) struct AuditPaths {
    pub(super) uncertain: FxHashSet<String>,
    pub(super) coverage: FxHashMap<String, u8>,
}

pub(super) fn classify(analysis: &Application<'_>, raw: &[RuleFinding]) -> AuditPaths {
    let failed: FxHashSet<_> = raw
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .map(|finding| finding.file.as_str())
        .collect();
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
        if package.is_none()
            || failed.contains(display.as_str())
            || below_failed_manifest(file, package, &failed_crates)
        {
            audit.uncertain.insert(display);
        } else {
            audit.coverage.insert(display, coverage);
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
