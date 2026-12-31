use super::{extract_dotnet, extract_go};

#[test]
fn incomplete_go_requests_do_not_create_client_paths() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/go-incomplete-client.go.txt"
    ));
    assert_eq!(extract_go(source), ["/literal-endpoint"]);

    let unclosed_context = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/go-unclosed-context.go.txt"
    ));
    assert_eq!(extract_go(unclosed_context), ["/before-unclosed-context"]);

    let incomplete_context = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/go-context-at-eof.go.txt"
    ));
    assert_eq!(extract_go(incomplete_context), ["/before-eof"]);
}

#[test]
fn incomplete_dotnet_type_arguments_do_not_create_client_paths() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/incomplete-client.cs.txt"
    ));
    assert_eq!(extract_dotnet(source), ["/before-incomplete-type"]);
}

#[test]
fn go_client_calls_in_raw_string_examples_are_not_edges() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/client.go"
    ));
    assert_eq!(extract_go(source), ["/exports", "/reports"]);
}

#[test]
fn go_post_form_records_the_target() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/native-http-evidence/go-service/client.go"
    ));
    assert!(extract_go(source).contains(&"/wrapped".to_owned()));
}
