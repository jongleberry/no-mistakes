#[test]
fn json_file_roles_omitted_when_empty_and_ordered_when_present() {
    use crate::codebase::dependencies::graph::ImportRoles;
    let root = p("/root");
    let entries = vec![
        NodeEntry {
            node: NodeId::file(p("/root/src/none.ts")),
            depth: 1,
            via: vec![EdgeKind::AssetImport],
            roles: ImportRoles::EMPTY,
        },
        NodeEntry {
            node: NodeId::file(p("/root/src/compiler.d.ts")),
            depth: 1,
            via: vec![EdgeKind::Import, EdgeKind::WorkspaceImport],
            roles: ImportRoles::COMPILER,
        },
        NodeEntry {
            node: NodeId::file(p("/root/src/runtime.js")),
            depth: 1,
            via: vec![EdgeKind::Import, EdgeKind::WorkspaceImport],
            roles: ImportRoles::RUNTIME,
        },
        NodeEntry {
            node: NodeId::file(p("/root/src/both.ts")),
            depth: 1,
            via: vec![EdgeKind::Import],
            roles: ImportRoles::BOTH,
        },
    ];
    let v = json_value(&["src/a.ts".to_string()], &entries, &root);
    let files = v["files"].as_array().unwrap();
    assert!(files[0].get("roles").is_none());
    assert_eq!(files[1]["roles"], serde_json::json!(["compiler"]));
    assert_eq!(files[2]["roles"], serde_json::json!(["runtime"]));
    assert_eq!(
        files[3]["roles"],
        serde_json::json!(["compiler", "runtime"])
    );
}
