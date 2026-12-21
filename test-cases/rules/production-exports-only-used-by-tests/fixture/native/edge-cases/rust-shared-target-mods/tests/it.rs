#[test]
fn uses_library_exports() {
    edge_shared::shared::helper();
    edge_shared::shared::only_tested();
    edge_shared::tool::tool_exposed();
}
