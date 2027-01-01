use super::*;

#[test]
fn configured_clients_match_individual_server_reports() {
    let root = repo_fixture(&["fixtures", "server-routes", "configured-clients"]);
    let reports = vec![
        json!({"type":"serverRoutes"}),
        json!({"type":"serverRouteEdges","includeDiagnostics":true}),
        json!({"type":"serverRouteRelated","roots":["api/items.ts"],"includeDiagnostics":true}),
    ];
    let calls: [SeparateCall; 3] = [
        crate::server_routes_json_impl,
        crate::server_route_edges_json_impl,
        crate::server_route_related_json_impl,
    ];
    let results = batch(&root, ".no-mistakes.yml", reports.clone());
    assert_eq!(results.len(), reports.len());
    for ((result, request), call) in results.iter().zip(&reports).zip(calls) {
        assert_eq!(*result, separate(&root, ".no-mistakes.yml", call, request));
        assert_eq!(result["diagnostics"][0]["file"], "src/unknown.ts");
        assert!(result["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge["calls"][0]["method"] == "POST" && edge["calls"][1]["line"] == 4));
    }
}
