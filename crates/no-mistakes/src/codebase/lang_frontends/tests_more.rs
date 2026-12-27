use super::test_support::{all_files, fixture, store_for};
use super::*;
use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use crate::codebase::lang_frontends::strip::mask_strings;

#[test]
fn python_masks_docstring_symbols_and_keeps_include_routes() {
    let root = fixture("python-celery-django");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_python_facts(&root, &files, &["app".into()], &store);
    let views = facts
        .files
        .values()
        .find(|file| file.path.ends_with("users/views.py"))
        .expect("views");
    assert!(!views.declarations.iter().any(|name| name == "LegacyUser"));
    let urls = facts
        .files
        .values()
        .find(|file| file.path.ends_with("app/urls.py") && !file.path.ends_with("api/urls.py"))
        .expect("urls");
    assert!(urls
        .route_handlers
        .iter()
        .any(|(route, handler)| route.is_empty() && handler.contains("user_list")));
    assert!(urls
        .route_targets
        .iter()
        .any(|target| target.ends_with("app/api/urls.py")));
    assert!(facts
        .files
        .values()
        .any(|file| file.path.ends_with("app/api/urls.py")
            && file.routes.iter().any(|route| route.path == "nested/")));
    assert!(!mask_strings(r#"x = "class Hidden:" """class Doc:""" 'ok'"#).contains("Hidden"));
    assert!(!super::strip::mask_strings(
        r#"'''@app.route("/docs")
def hidden():
    pass
'''
@app.route("/users")
"#
    )
    .contains("/docs"));
}

#[test]
fn php_collects_invokable_routes_and_fq_should_queue() {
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
        .any(|(route, handler)| route == "/ping" && handler.contains("PingController")));
    let fq = facts
        .files
        .values()
        .find(|file| file.path.ends_with("FqJob.php"))
        .expect("fq job");
    assert!(!fq.queue_workers.is_empty());
}

#[test]
fn kafka_captures_every_subscription_array_topic() {
    let (_, consumes) = extract_kafka_topics_for(
        r#"consumer.subscribe(["orders", "payments"]);"#,
        KafkaFile::Shared,
    );
    assert!(consumes.iter().any(|topic| topic == "orders"));
    assert!(consumes.iter().any(|topic| topic == "payments"));
}

#[test]
fn go_skips_test_files_and_scopes_package_modules() {
    let root = fixture("go-asynq");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_go_facts(&root, &files, &["worker".into()], &store);
    let test = facts
        .files
        .values()
        .find(|file| file.path.ends_with("ping_test.go"))
        .expect("test");
    assert!(test.module.is_some());
    assert!(facts
        .files_by_module
        .get(test.module.as_ref().expect("test module"))
        .is_none_or(|paths| paths.iter().all(|path| !path.ends_with("_test.go"))));
    let dot = facts
        .files
        .values()
        .find(|file| file.path.ends_with("pkg/dot.go"))
        .expect("dot import");
    let mail = "example.com/worker/worker/mail";
    assert!(dot.imports.iter().any(|import| import == mail));
    let pkg_user = facts
        .files
        .values()
        .find(|file| file.path.ends_with("pkg/user.go"))
        .expect("pkg user");
    assert_ne!(
        pkg_user.module.as_deref(),
        facts
            .files
            .values()
            .find(|file| file.path.ends_with("mail/user.go"))
            .and_then(|file| file.module.as_deref())
    );
    assert!(pkg_user
        .declarations
        .iter()
        .any(|name| name == "DefaultTimeout"));
}

#[test]
fn rust_expands_grouped_use_trees() {
    let root = fixture("rust-mods");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_rust_facts(&root, &files, &[".".into()], &store);
    let lib = facts
        .files
        .values()
        .find(|file| file.path.ends_with("lib.rs"))
        .expect("lib");
    assert!(lib.imports.iter().any(|import| import == "aaa"));
    assert!(lib.imports.iter().any(|import| import == "mail"));
}

#[test]
fn ruby_captures_qualified_constants() {
    let root = fixture("rails-jobs");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_ruby_facts(&root, &files, &[".".into()], &store);
    let controller = facts
        .files
        .values()
        .find(|file| file.path.ends_with("controllers/users_controller.rb"))
        .expect("controller");
    assert!(controller
        .references
        .iter()
        .any(|name| name == "Admin::User"));
    assert!(facts.declarations.contains_key("Admin::User"));
}

#[test]
fn django_shared_mounts_expand_each_module_once_for_one_suffix() {
    let root = fixture("../../test-cases/codebase-analysis/django-shared/fixture");
    let files = all_files(&root);
    let facts = collect_python_facts(&root, &files, &["app".into()], &store_for(&files));
    let child = &facts.files[&root.join("app/child.py")];
    let mut visited = 0;
    let projected = django_routes::project_with_observer(
        &root,
        child,
        &facts.files,
        |_| true,
        |_| visited += 1,
    )
    .unwrap();
    assert_eq!(visited, 6);
    assert_eq!(projected.routes.len(), 1);
    assert_eq!(projected.routes[0].path, "v/v/v/users/");
}

#[test]
fn local_celery_groups_are_not_task_enqueues() {
    let root = fixture("../../test-cases/codebase-analysis/python-factory/fixture");
    let files = all_files(&root);
    let facts = collect_python_facts(&root, &files, &["app".into()], &store_for(&files));
    let jobs = &facts.files[&root.join("app/jobs.py")];
    assert_eq!(jobs.queue_enqueues, ["batch"]);
}
