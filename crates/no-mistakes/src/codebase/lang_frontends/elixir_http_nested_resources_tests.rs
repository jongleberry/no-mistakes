use super::extract_http_routes;

#[test]
fn nested_resources_do_block_emits_nothing_and_pops_on_end() {
    let routes = extract_http_routes(
        r#"
    resources "/users", UserController do # nested resources
      resources "/posts", PostController
      get "/profile", UserController, :profile
      scope "/admin" do
        get "/audit", AuditController, :index
      end
    end
    get "/after", UserController, :index
"#,
    );
    assert_eq!(
        routes,
        vec![("/after".into(), "UserController.index".into())]
    );
}

#[test]
fn parenthesized_and_inline_resources_blocks_behave_safely() {
    let routes = extract_http_routes(
        r#"
    resources("/users", UserController) do
      resources "/posts", PostController
    end
    resources "/inline", C, do: get("/hidden", C, :i)
    resources "/inline2", C do get "/hidden2", C, :i end
    get "/visible", C, :i
"#,
    );
    assert_eq!(routes, vec![("/visible".into(), "C.i".into())]);
}

#[test]
fn unclosed_resources_do_block_silences_remaining_routes() {
    let routes = extract_http_routes(
        r#"
    resources "/users", UserController do
      resources "/posts", PostController
    get "/leaked", UserController, :index
"#,
    );
    assert!(routes.is_empty(), "{routes:?}");
}

#[test]
fn multiline_resources_call_with_do_block_emits_nothing_and_pops_on_end() {
    let routes = extract_http_routes(
        r#"
    resources(
      "/users",
      UserController
    ) do
      resources "/posts", PostController
    end
    resources "/orgs",
      OrgController do
      resources "/teams", TeamController
    end
    resources(
      "/bare(\"quoted\")",
      BareController
    )
    get "/visible", UserController, :index
"#,
    );
    assert_eq!(
        routes,
        vec![("/visible".into(), "UserController.index".into())]
    );
}

#[test]
fn escaped_quotes_and_sigils_do_not_corrupt_resources_scanning() {
    let routes = extract_http_routes(
        r##"
    resources "/users", UserController, private: %{note: "\"#"} do
      get "/profile", UserController, :profile
    end
    resources "/sigil-hash", UserController, private: %{note: ~s|#|} do
      get "/hidden", UserController, :hidden
    end
    resources "/sigil-paren", UserController, private: %{label: ~s|(|, a: ~s|\|(|, b: ~S|\|, c: ~R/(/, d: ~w[(], e: ~W{(}, f: ~MY2<(>, g: ~s"(", h: ~c'(', i: ~s(a)}
    resources "/not-sigil", UserController, private: %{op: a ~> b, bare: ~a x}
    get "/health", HealthController, :index
"##,
    );
    assert_eq!(
        routes,
        vec![("/health".into(), "HealthController.index".into())]
    );
}
