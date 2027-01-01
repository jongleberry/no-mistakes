use super::*;

#[test]
fn configured_clients_keep_sites_through_both_directions() {
    let root = root_fixture("configured-clients");
    let indexed = analyze_project_indexed(&root, None, &[]).unwrap();
    let report = indexed.report();
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].file, "src/unknown.ts");
    assert_eq!(report.diagnostics[0].line, 2);
    assert_eq!(indexed.edge_view(&[], None), report.edges);
    let roots = ["api/items.ts".to_owned()];
    let both = indexed.related(&roots, RelatedDirection::Both);
    assert_eq!(both, related(report, &roots, RelatedDirection::Both));
    let mut sites = Vec::new();
    for edge in report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::ClientCall)
    {
        assert_eq!(edge.to, "/items/*");
        assert!(!edge.calls.is_empty());
        for call in &edge.calls {
            sites.push((
                edge.from.as_str(),
                call.line,
                call.method.as_str(),
                call.path.as_str(),
            ));
        }
    }
    assert_eq!(
        &sites[..2],
        &[
            ("src/page.tsx", 3, "POST", "/items/7"),
            ("src/page.tsx", 4, "POST", "/items/8")
        ]
    );
    assert_eq!(sites.len(), 4);
    assert_eq!(sites[2].0, "src/use-item.ts");
    assert_eq!(sites[2].2, "GET");
    assert_eq!(sites[2].3, "/items/*");
    assert_eq!(
        sites[3],
        ("src/verbs.ts", 3, "unknown", "/items/42?view=card")
    );
    let contracts = analyze_contracts(&root, None, report, &[]).unwrap();
    assert!(contracts
        .client_refs
        .iter()
        .any(|site| site.file == "src/verbs.ts"
            && site.line == 3
            && site.query_params == ["view"]));
    assert!(both
        .iter()
        .any(|e| e.to == "src/page.tsx" && e.calls.len() == 2));
}
