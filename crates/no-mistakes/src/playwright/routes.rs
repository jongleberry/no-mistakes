pub use no_mistakes_playwright::routes::Route;
use std::path::Path;

pub(crate) fn collect_routes_from_snapshot(
    frontend_root: &Path,
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
) -> Vec<Route> {
    let visible_paths = snapshot.paths_for(frontend_root);
    let classifier = snapshot.classifier_for(frontend_root);
    no_mistakes_playwright::routes::collect_routes(frontend_root, &visible_paths, |file| {
        classifier
            .classification_for(file)
            .is_some_and(crate::codebase::ts_source::FileClassification::target_is_file)
    })
}
