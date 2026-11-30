use super::{extract_http_routes, new_elixir_parser};

#[test]
fn tree_sitter_elixir_grammar_loads_and_parses() {
    let mut parser = new_elixir_parser();
    let tree = parser
        .parse(
            "defmodule Router do\n  get \"/ping\", PingController, :index\nend\n",
            None,
        )
        .expect("tree-sitter-elixir should parse Elixir source");
    assert!(!tree.root_node().has_error());
}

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
fn escaped_quotes_sigils_char_literals_and_interpolations_scan_safely() {
    let routes = extract_http_routes(
        r##"
    resources "/users", UserController, private: %{note: "\"#"} do
      get "/profile", UserController, :profile
    end
    resources "/interp", UserController, private: %{note: "#{inspect("#", %{k: 1})}"} do
      get "/interp-hidden", UserController, :hidden
    end
    resources "/sigil-hash", UserController, private: %{note: ~s|#{inspect("|")}#|} do
      get "/hidden", UserController, :hidden
    end
    resources "/sigil-paren", UserController, private: %{label: ~s|(|, a: ~s|\|(|, b: ~S|\a|, b2: ~S|\|(|, c: ~R/(/, d: ~w[(], e: ~W{(}, f: ~MY2<(>, g: ~s"(", h: ~c'(', i: ~s(a)}
    resources "/char-lit", UserController, private: %{marker: ?(, esc: ?\(, space: ? , pred: ok?(1)}
    resources "/not-sigil", UserController, private: %{op: a ~> b}
    get "/health", HealthController, :index
"##,
    );
    assert_eq!(
        routes,
        vec![("/health".into(), "HealthController.index".into())]
    );
}

#[test]
fn multiline_list_and_map_options_keep_resources_header_pending() {
    let routes = extract_http_routes(
        r#"
    resources "/users", UserController,
      only: [
        :show
      ] do
      get "/profile", UserController, :profile
    end
    resources "/orgs", OrgController,
      private: %{
        role: :admin
      } do
      resources "/teams", TeamController
    end
    get "/visible", UserController, :index
"#,
    );
    assert_eq!(
        routes,
        vec![("/visible".into(), "UserController.index".into())]
    );
}

#[test]
fn non_route_argument_shapes_and_verb_blocks_are_ignored() {
    let routes = extract_http_routes(
        r#"
    scope do
      get "/no-scope-arg", C, :index
    end
    resources()
    resources "/dyn-ctrl", controller
    get()
    get "", C, :index
    get """
    /heredoc
    """, C, :index
    get "/dyn-ctrl", controller, :index
    get "/spaced", MyApp . UserController, :index
    get "/dyn-act", C, action
    get "/quoted-act", C, :"bad-action"
    get "/bang-act", C, :show!
    get "/with-block", C, :index do
      :ok
    end
    get "/underscore", C, :_private_index
"#,
    );
    assert_eq!(
        routes,
        vec![("/underscore".into(), "C._private_index".into())]
    );
}

#[test]
fn definition_heads_are_skipped_and_block_bodies_are_walked() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/phoenix-nested-resources/lib/my_app_web/router.ex"
    ));
    let routes = extract_http_routes(source);
    let paths: Vec<_> = routes.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/after-inline",
            "/api/after-nested",
            "/definition-body",
            "/health"
        ]
    );
}

#[test]
fn comments_do_not_count_as_phoenix_call_arguments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/router.ex"
    ));
    let routes = extract_http_routes(source);
    assert_eq!(routes.len(), 8, "{routes:?}");
    assert!(routes.contains(&("/api/health".into(), "HealthController.index".into())));
    assert!(routes.contains(&("/api/teams/:id".into(), "TeamController.show".into())));
}

#[test]
fn keyword_definition_walks_only_the_do_body() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/keyword-definition.ex"
    ));
    assert_eq!(
        extract_http_routes(source),
        [("/health".into(), "HealthController.index".into())]
    );
}

#[test]
fn incomplete_scope_boundaries_ignore_comments() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/incomplete-scope.ex"
    ));
    assert_eq!(
        extract_http_routes(source),
        [("/api/ready".into(), "ReadyController.show".into())]
    );
}

#[test]
fn unrelated_error_does_not_hide_bare_resources() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/elixir-route-arguments/unrelated-error.ex"
    ));
    let routes = extract_http_routes(source);
    assert_eq!(routes.len(), 8, "{routes:?}");
    assert!(routes.contains(&("/users/:id".into(), "UserController.show".into())));
    assert!(routes.contains(&("/after".into(), "HealthController.index".into())));
}
