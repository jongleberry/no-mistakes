use super::{analyze_project, fixture};
use crate::server_routes::graph::prepare_analysis;

#[test]
fn server_import_demand_tracks_possible_autoload_sources() {
    for name in ["express", "hono", "fastify-imported"] {
        let prepared = prepare_analysis(&fixture(name), None).unwrap();
        assert!(!prepared.facts.plan().imports, "{name}");
    }
    for name in ["fastify-loads", "escaped-loader"] {
        let prepared = prepare_analysis(&fixture(name), None).unwrap();
        assert!(prepared.facts.plan().imports, "{name}");
    }
    let report = analyze_project(&fixture("escaped-loader"), None, &[]).unwrap();
    assert!(report.routes.is_empty());
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic
            .affected_files
            .iter()
            .any(|file| file == "routes/leaf.ts")
    }));
}
