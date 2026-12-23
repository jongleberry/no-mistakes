use super::{Application, NoMistakesConfig, Path, RuleFinding, SourceStore};
use crate::codebase::rules::allow_audit::DeletedRows;
use no_mistakes_rules_quality::complexity::ComplexityBaseline;

pub(super) fn deleted_rows(
    root: &Path,
    config: &NoMistakesConfig,
    app: &Application<'_>,
    sources: &SourceStore,
    baseline: Option<&ComplexityBaseline>,
) -> Vec<RuleFinding> {
    let Some(deleted) = DeletedRows::new(root, config, app.rule, sources) else {
        return Vec::new();
    };
    let lists = baseline.map(|doc| {
        [
            ("entries", doc.functions.entries.as_slice()),
            ("fileTotals", doc.total_rows.as_slice()),
        ]
    });
    deleted.findings(
        app.options.baseline_file.as_deref(),
        lists.as_ref().map_or(&[], |lists| lists.as_slice()),
        &app.options.exceptions,
    )
}
