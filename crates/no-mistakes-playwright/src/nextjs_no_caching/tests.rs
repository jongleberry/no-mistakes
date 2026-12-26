#[test]
fn const_scope_ignores_records_when_no_scope_is_open() {
    let mut scopes = super::const_values::ConstScopes::empty();
    super::const_values::record_unknown(&mut scopes, "mode");
    super::const_values::pop_scope(&mut scopes);
    assert!(super::const_values::lookup(&scopes, "mode").is_none());
    assert!(super::extract(
        std::path::Path::new("page.tsx"),
        "export default function Page() { return null; }",
    )
    .unwrap()
    .is_empty());
}
