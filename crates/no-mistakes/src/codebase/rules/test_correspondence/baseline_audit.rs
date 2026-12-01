use super::{Application, Language, Path, RuleFinding};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::FxHashSet;

#[derive(Default)]
pub(super) struct AuditPaths {
    pub(super) checked: FxHashSet<String>,
    pub(super) uncertain: FxHashSet<String>,
}

pub(super) fn classify(analysis: &Application<'_>, raw: &[RuleFinding]) -> AuditPaths {
    let failed: FxHashSet<_> = raw.iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .map(|finding| finding.file.as_str())
        .collect();
    let failed_crates: FxHashSet<_> = if analysis.layout.options.language == Language::Rust {
        analysis.graph.rust_test_facts.failed_manifests.iter()
            .filter_map(|manifest| manifest.parent())
            .collect()
    } else {
        FxHashSet::default()
    };
    let mut audit = AuditPaths::default();
    for &file in &analysis.inventory {
        let display = relative_slash_path(analysis.root, file);
        let package = analysis.package(file);
        if package.is_none() || failed.contains(display.as_str()) || below_failed_manifest(file, package, &failed_crates) {
            audit.uncertain.insert(display);
        } else {
            audit.checked.insert(display);
        }
    }
    audit
}

fn below_failed_manifest(file: &Path, package: Option<&Path>, failed_crates: &FxHashSet<&Path>) -> bool {
    !failed_crates.is_empty()
        && file
            .ancestors()
            .take_while(|ancestor| Some(*ancestor) != package)
            .any(|ancestor| failed_crates.contains(ancestor))
}
