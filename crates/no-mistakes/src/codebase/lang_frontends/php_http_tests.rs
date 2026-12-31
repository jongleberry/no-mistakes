use super::*;

#[test]
fn laravel_literal_routes_still_extract() {
    let source = r#"
Route::get('/api/users', [UserController::class, 'index']);
"#;
    let routes = extract_laravel_routes(source);
    assert!(routes.iter().any(|(path, _)| path == "/api/users"));
}

#[test]
fn laravel_resource_expands_collection_and_member_paths() {
    let source = r#"
Route::resource('users', UserController::class);
Route::resource('/posts', \App\Http\Controllers\PostController::class);
"#;
    let routes = extract_laravel_routes(source);
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/users" && handler.contains("UserController") }));
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/users/:user" && handler.contains("UserController") }));
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/posts" && handler.contains("PostController") }));
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/posts/:post" && handler.contains("PostController") }));
    assert!(routes.contains(&("/users".into(), "UserController".into())));
    assert!(routes
        .iter()
        .all(|(path, handler)| path != "/users/create" && handler != "UserController.index"));
}

#[test]
fn laravel_resource_trailing_comma_still_expands() {
    let routes = extract_laravel_routes("Route::resource('users', UserController::class,);\n");
    assert!(routes.iter().any(|(path, _)| path == "/users"));
    assert!(routes.iter().any(|(path, _)| path == "/users/:user"));
}

#[test]
fn laravel_api_resource_expands_collection_and_member_paths() {
    let source = r#"
Route::apiResource('accounts', UserController::class);
Route::apiResource('/posts', \App\Http\Controllers\PostController::class);
"#;
    let routes = extract_laravel_routes(source);
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/accounts" && handler.contains("UserController") }));
    assert!(routes.iter().any(|(path, handler)| {
        path == "/accounts/:account" && handler.contains("UserController")
    }));
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/posts" && handler.contains("PostController") }));
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/posts/:post" && handler.contains("PostController") }));
    assert!(routes.contains(&("/accounts".into(), "UserController".into())));
    assert!(routes.iter().all(|(path, handler)| {
        path != "/accounts/create" && handler != "UserController.index"
    }));
}

#[path = "php_http_resource_tests.rs"]
mod resource_tests;

#[test]
fn symfony_attribute_literal_routes_extract() {
    let source = r#"<?php
#[Route('/health', methods: ['GET'])]
class Health { public function __invoke() {} }
#[Route('/items')]
class ItemController {
    #[Route('/{id}', methods: ['POST'])]
    public function update() {}
    #[Route($prefix . '/users')]
    public function users() {}
}
"#;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let mut file = LangFileFacts {
        php_names: Some(Box::new(
            super::super::super::correspondence_symbols::php_symbols(tree.root_node(), source),
        )),
        ..Default::default()
    };
    let mut contributions = Default::default();
    super::super::routes::attributes(tree.root_node(), source, &mut file, &mut contributions);
    let mut facts = super::super::LangFactMap::default();
    facts.files.insert(file.path.clone(), file);
    super::super::routes::link(
        &mut facts,
        &Default::default(),
        vec![(vec![], contributions)],
        &Default::default(),
    );
    let file = facts.files.values().next().unwrap();
    assert_eq!(
        file.routes
            .iter()
            .map(|r| (r.method.as_str(), r.path.as_str()))
            .collect::<Vec<_>>(),
        [("GET", "/health"), ("POST", "/items/{id}")]
    );
    assert_eq!(file.route_diagnostics.len(), 1);
}

#[test]
fn symfony_unresolved_application_parents_and_traits_warn_but_vendor_bases_do_not() {
    let source = r#"<?php
namespace App;
use Symfony\Bundle\FrameworkBundle\Controller\AbstractController;
#[Route('/missing-parent')]
class MissingParent extends MissingBase {}
#[Route('/missing-trait')]
class MissingTraitUser { use MissingTrait; }
#[Route('/vendor')]
class Vendor extends AbstractController {}
"#;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let mut file = LangFileFacts {
        php_names: Some(Box::new(
            super::super::super::correspondence_symbols::php_symbols(tree.root_node(), source),
        )),
        ..Default::default()
    };
    let mut contributions = Default::default();
    super::super::routes::attributes(tree.root_node(), source, &mut file, &mut contributions);
    let mut facts = super::super::LangFactMap::default();
    facts.files.insert(file.path.clone(), file);
    super::super::routes::link(
        &mut facts,
        &Default::default(),
        vec![(vec![], contributions)],
        &Default::default(),
    );
    let file = facts.files.values().next().unwrap();
    let diagnostics = file
        .route_diagnostics
        .iter()
        .filter(|(_, message)| message.contains("parent or trait"))
        .collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 2, "{:#?}", file.route_diagnostics);
    assert!(diagnostics.iter().all(|(_, message)| {
        message == "Symfony controller parent or trait is unresolved. Inherited routes may be missing."
    }));
}

#[test]
fn yaml_literal_routes_extract() {
    let source = r#"
users:
  path: /users
  controller: App\Controller\UsersController
"#;
    let routes = extract_yaml_routes(source);
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/users" && handler.contains("UsersController") }));
}

#[test]
fn yaml_controller_before_path_extracts() {
    let source = r#"
item:
  controller: App\Controller\ItemController
  path: /items
"#;
    let routes = extract_yaml_routes(source);
    assert!(routes
        .iter()
        .any(|(path, handler)| { path == "/items" && handler == "App.Controller.ItemController" }));
}
