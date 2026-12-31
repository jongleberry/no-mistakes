#[test]
fn dotnet_client_lexical_gate_covers_supported_call_forms() {
    assert!(super::may_have_dotnet_facts(
        r#"client.GetAsync("/users")"#
    ));
    assert!(super::may_have_dotnet_facts(
        r#"new HttpRequestMessage(HttpMethod.Post, "/users")"#
    ));
    assert!(!super::may_have_dotnet_facts(
        "class Users { public void List() {} }"
    ));
}
