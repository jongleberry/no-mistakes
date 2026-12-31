use super::test_support::{all_files, fixture, store_for};
use super::*;

#[test]
fn python_collects_relative_import_celery_and_django_routes() {
    let root = fixture("python-celery-django");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_python_facts(&root, &files, &["app".into()], &store);
    let views = facts
        .files
        .keys()
        .find(|path| path.ends_with("users/views.py"))
        .cloned()
        .expect("views");
    assert!(facts.files[&views]
        .imports
        .iter()
        .any(|import| import == "app.users.models" || import.ends_with(".models")));
    let urls = facts
        .files
        .values()
        .find(|file| file.path.ends_with("app/urls.py") && !file.path.ends_with("api/urls.py"))
        .expect("urls");
    assert!(urls
        .imports
        .iter()
        .any(|import| import == "app.users.views"));
    assert_eq!(
        facts.files[&views].module.as_deref(),
        Some("app.users.views")
    );
    let tasks = facts
        .files
        .values()
        .find(|file| file.path.ends_with("tasks.py"))
        .expect("tasks");
    assert_eq!(tasks.queue_workers, ["mail.send_welcome"]);
    let enqueue = facts
        .files
        .values()
        .find(|file| file.path.ends_with("enqueue.py"))
        .expect("enqueue");
    assert!(enqueue.imports.iter().any(|import| import == "app.tasks"));
    assert!(enqueue
        .imports
        .iter()
        .any(|import| import == "app.users.models"));
    assert_eq!(enqueue.queue_enqueues, ["mail.send_welcome"]);
    assert_eq!(enqueue.enqueue_lines, [5]);
    assert!(urls
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "api/users/" && handler.contains("user_list")));
    assert!(urls
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "users/" && handler.contains("UserView")));
}

#[test]
fn python_collects_flask_and_fastapi_literal_routes() {
    let root = fixture("python-flask-fastapi");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_python_facts(&root, &files, &[".".into()], &store);
    let flask = facts
        .files
        .values()
        .find(|file| file.path.ends_with("flask_app.py"))
        .expect("flask");
    assert!(flask
        .routes
        .iter()
        .any(|route| route.path == "/users" && route.handler == "users"));
    assert!(flask
        .routes
        .iter()
        .any(|route| route.path == "/ping" && route.handler == "ping"));
    let fastapi = facts
        .files
        .values()
        .find(|file| file.path.ends_with("fastapi_app.py"))
        .expect("fastapi");
    assert!(fastapi
        .routes
        .iter()
        .any(|route| route.path == "/health" && route.handler == "health"));
    let computed = facts
        .files
        .values()
        .find(|file| file.path.ends_with("computed.py"))
        .expect("computed");
    assert!(computed.routes.is_empty());
}

#[test]
fn go_collects_http_literal_routes() {
    let root = fixture("go-http");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_go_facts(&root, &files, &[".".into()], &store);
    let routes = facts
        .files
        .values()
        .find(|file| file.path.ends_with("routes.go"))
        .expect("routes");
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/health" && handler == "Health"));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/users" && handler == "Users"));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/items" && handler == "CreateItem"));
    assert!(routes.queue_workers.is_empty());
    let computed = facts
        .files
        .values()
        .find(|file| file.path.ends_with("computed.go"))
        .expect("computed");
    assert!(computed.route_handlers.is_empty());
}

#[test]
fn go_raw_string_examples_do_not_create_graph_facts() {
    let root = fixture("../../test-cases/lang-frontends/http-client-boundaries/fixture");
    let path = root.join("client.go");
    let files = [path.clone()];
    let store = store_for(&files);
    let facts = collect_go_facts(&root, &files, &[".".into()], &store);
    let file = &facts.files[&path];
    assert_eq!(file.queue_enqueues, ["mail:retry", "mail:welcome"]);
    assert_eq!(file.queue_workers, ["mail:welcome"]);
    assert_eq!(file.route_handlers, [("/ready".into(), "Ready".into())]);
    assert_eq!(file.http_calls, ["/exports", "/reports"]);
    assert!(!file.imports.iter().any(|import| import.contains("ghost")));
}

#[test]
fn go_asynq_requires_import_excludes_http_patterns_and_reads_raw_literals() {
    let root = fixture("../../test-cases/lang-frontends/go-asynq-http/fixture");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_go_facts(&root, &files, &[".".into()], &store);
    let server = facts
        .files
        .values()
        .find(|file| file.path.ends_with("server.go"))
        .expect("server");
    assert!(server.queue_enqueues.is_empty());
    assert!(server.queue_workers.is_empty());
    let mixed = facts
        .files
        .values()
        .find(|file| file.path.ends_with("mixed.go"))
        .expect("mixed");
    assert_eq!(
        mixed.queue_enqueues,
        vec!["mail/welcome".to_string(), "mail:welcome".to_string()]
    );
    assert_eq!(
        mixed.queue_workers,
        vec!["mail/welcome".to_string(), "mail:welcome".to_string()]
    );
    let register = facts
        .files
        .values()
        .find(|file| file.path.ends_with("register.go"))
        .expect("register");
    assert!(register.queue_enqueues.is_empty());
    assert_eq!(register.queue_workers, vec!["mail:delegated".to_string()]);
    let raw_import = facts
        .files
        .values()
        .find(|file| file.path.ends_with("raw_import.go"))
        .expect("raw_import");
    assert_eq!(
        raw_import.queue_enqueues,
        vec!["mail:delegated".to_string()]
    );
    assert!(raw_import.queue_workers.is_empty());
}

#[test]
fn go_collects_asynq_task_and_handler() {
    let root = fixture("go-asynq");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_go_facts(&root, &files, &["worker".into()], &store);
    let enqueue = facts
        .files
        .values()
        .find(|file| file.path.ends_with("enqueue.go"))
        .expect("enqueue");
    assert!(enqueue.imports.iter().any(|import| import == "fmt"));
    assert!(enqueue
        .imports
        .iter()
        .any(|import| import == "github.com/hibiken/asynq"));
    assert_eq!(enqueue.queue_enqueues, vec!["mail:welcome".to_string()]);
    let tasks = facts
        .files
        .values()
        .find(|file| file.path.ends_with("tasks.go"))
        .expect("tasks");
    assert_eq!(tasks.queue_workers, vec!["mail:welcome".to_string()]);
    assert!(tasks
        .declarations
        .iter()
        .any(|name| name == "WelcomePayload" || name == "HandleWelcome"));
    let nested = collect_go_facts(&root, &files, &[".".into(), "nested".into()], &store);
    let mail = nested
        .files
        .values()
        .find(|file| file.path.ends_with("nested/mail.go"))
        .expect("nested");
    assert_eq!(mail.module.as_deref(), Some("example.com/nested"));
}

#[cfg(unix)]
#[test]
fn go_root_fallback_preserves_unix_backslash() {
    let saved = fixture("go-backslash-root");
    let materialized = crate::test_support::materialize_saved_fixture(&saved);
    let root = materialized.path();
    let module_root = root.join(r"service\api");
    std::fs::rename(root.join("root"), &module_root).unwrap();
    let file = module_root.join("main.go");
    let files = vec![file.clone()];
    let store = store_for(&files);
    let facts = collect_go_facts(root, &files, &[r"service\api".into()], &store);
    assert_eq!(facts.files[&file].module.as_deref(), Some(r"service\api"));
}

#[test]
fn rust_collects_use_and_declaration() {
    let root = fixture("rust-mods");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_rust_facts(&root, &files, &[".".into()], &store);
    let lib = facts
        .files
        .values()
        .find(|file| file.path.ends_with("lib.rs"))
        .expect("lib");
    assert!(lib.imports.iter().any(|import| import == "mail"));
    assert!(lib.mods.iter().any(|name| name == "mail"));
    assert!(facts
        .files
        .values()
        .any(|file| file.module.as_deref() == Some("mail")));
    assert!(facts.declarations.contains_key("Welcome"));
    assert!(facts
        .files
        .values()
        .all(|file| { file.queue_enqueues.is_empty() && file.queue_workers.is_empty() }));
}

#[test]
fn rails_collects_route_and_active_job() {
    let root = fixture("rails-jobs");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_ruby_facts(&root, &files, &[".".into()], &store);
    let routes = facts
        .files
        .values()
        .find(|file| file.path.ends_with("routes.rb"))
        .expect("routes");
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/api/users" && handler == "users#index"));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/admin/users" && handler == "admin/users#index"));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/users" && handler == "users#index"));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/users/:id" && handler == "users#show"));
    assert!(routes
        .route_handlers
        .iter()
        .all(|(route, _)| route != "/hidden" && route != "/profile" && route != "/accounts"));
    assert!(facts.declarations.contains_key("Admin::UsersController"));
    let controller = facts
        .files
        .values()
        .find(|file| file.path.ends_with("controllers/users_controller.rb"))
        .expect("controller");
    assert_eq!(controller.queue_enqueues, vec!["WelcomeJob".to_string()]);
    let notifier = facts
        .files
        .values()
        .find(|file| file.path.ends_with("notifier.rb"))
        .expect("notifier");
    assert!(notifier.references.iter().any(|name| name == "Admin::User"));
    let dynamic = facts
        .files
        .values()
        .find(|file| file.path.ends_with("dynamic.rb"))
        .expect("dynamic");
    assert!(dynamic.references.iter().all(|name| name != "Admin::User"));
}

#[cfg(unix)]
#[test]
fn ruby_require_relative_stem_preserves_unix_backslash() {
    let root = fixture("ruby-backslash-stem");
    let file = root.join("app/controllers/consumer.rb");
    let files = vec![file.clone()];
    let store = store_for(&files);
    let facts = collect_ruby_facts(&root, &files, &["app".into()], &store);
    let imports = &facts.files[&file].imports;
    assert!(
        imports.iter().any(|import| import == r"widget\api"),
        "{imports:?}"
    );
}

#[test]
fn php_collects_symfony_routes_and_messenger() {
    let root = fixture("php-symfony");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_php_facts(&root, &files, &[".".into()], Some("symfony"), &store);
    let controller = facts
        .files
        .values()
        .find(|file| file.path.ends_with("HealthController.php"))
        .expect("controller");
    assert!(controller
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/health" && handler.contains("HealthController")));
    let yaml = facts
        .files
        .values()
        .find(|file| file.path.ends_with("routes.yaml"))
        .expect("yaml");
    assert!(yaml
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/users" && handler.contains("UsersController")));
    let enqueue = facts
        .files
        .values()
        .find(|file| file.path.ends_with("Enqueue.php"))
        .expect("enqueue");
    assert!(enqueue
        .queue_enqueues
        .iter()
        .any(|name| name.contains("WelcomeMessage")));
    let handler = facts
        .files
        .values()
        .find(|file| file.path.ends_with("WelcomeHandler.php"))
        .expect("handler");
    assert!(handler
        .queue_workers
        .iter()
        .any(|name| name.contains("WelcomeHandler") || name.contains("WelcomeMessage")));
    let computed = facts
        .files
        .values()
        .find(|file| file.path.ends_with("Computed.php"))
        .expect("computed");
    assert!(computed.route_handlers.is_empty());
    assert!(computed.queue_enqueues.is_empty());
}

#[test]
fn php_collects_laravel_route_and_dispatch() {
    let root = fixture("php-laravel");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_php_facts(&root, &files, &[".".into()], Some("laravel"), &store);
    let routes = facts
        .files
        .values()
        .find(|file| file.path.ends_with("web.php"))
        .expect("routes");
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, _)| route == "/api/users"));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/users" && handler.contains("UserController")));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/users/:user" && handler.contains("UserController")));
    assert!(routes
        .route_handlers
        .iter()
        .any(|(route, handler)| route == "/accounts" && handler.contains("UserController")));
    assert!(routes.route_handlers.iter().any(|(route, handler)| {
        route == "/accounts/:account" && handler.contains("UserController")
    }));
    assert!(routes.route_handlers.iter().any(|(route, handler)| {
        route == "/hidden" && handler.ends_with("UserController.index")
    }));
    assert!(routes
        .route_handlers
        .iter()
        .all(|(route, _)| !route.starts_with("/hidden/")));
    let job = facts
        .files
        .values()
        .find(|file| file.path.ends_with("SomeJob.php"))
        .expect("job");
    assert!(!job.queue_workers.is_empty());
    assert!(job
        .declarations
        .iter()
        .any(|name| name == "App.Jobs.SomeJob" || name == "SomeJob"));
    assert!(facts
        .declarations
        .keys()
        .any(|name| name.contains("Mailer")));
    assert!(routes
        .imports
        .iter()
        .any(|import| import == "App.Jobs.SomeJob"));
    assert!(routes.imports.iter().all(|import| !import.contains(" as ")));
}

#[test]
fn second_language_collect_reuses_source_store_reads() {
    let root = fixture("python-celery-django");
    let files = all_files(&root);
    let inventory = std::sync::Arc::new(crate::codebase::ts_source::FileInventory::from_paths(
        &files,
    ));
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let store = crate::codebase::ts_source::SourceStore::new_observed(
        inventory,
        Some(std::sync::Arc::clone(&observer)),
    );
    let first = collect_python_facts(&root, &files, &["app".into()], &store);
    assert!(!first.files.is_empty());
    let reads_after_first = observer
        .snapshot()
        .work
        .get("source.reads")
        .copied()
        .unwrap_or(0);
    assert!(reads_after_first > 0);
    let second = collect_python_facts(&root, &files, &["app".into()], &store);
    assert_eq!(first, second);
    let reads_after_second = observer
        .snapshot()
        .work
        .get("source.reads")
        .copied()
        .unwrap_or(0);
    assert_eq!(reads_after_first, reads_after_second);
}
