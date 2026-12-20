use super::test_support::{all_files, fixture, store_for};
use super::*;

#[test]
fn go_skips_unconfigured_nested_modules() {
    let root = fixture("go-asynq");
    let files = all_files(&root);
    let store = store_for(&files);
    let outer_only = collect_go_facts(&root, &files, &[".".into()], &store);
    assert!(outer_only
        .files
        .values()
        .all(|file| !file.path.ends_with("nested/mail.go")));
    assert!(outer_only
        .files
        .values()
        .any(|file| file.path.ends_with("enqueue.go")));
}

#[test]
fn ruby_require_relative_uses_normalized_module_key() {
    let root = fixture("rails-jobs");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_ruby_facts(&root, &files, &[".".into()], &store);
    let controller = facts
        .files
        .values()
        .find(|file| file.path.ends_with("controllers/users_controller.rb"))
        .expect("controller");
    let job = facts
        .files
        .values()
        .find(|file| file.path.ends_with("jobs/welcome_job.rb"))
        .expect("job");
    let key = job.module.as_deref().expect("job module");
    assert!(
        controller.imports.iter().any(|import| import == key),
        "require_relative should match normalized module {key}"
    );
    assert!(!controller
        .imports
        .iter()
        .any(|import| import.contains("/../")));
}

#[test]
fn php_queue_identities_are_namespace_qualified() {
    let root = fixture("php-laravel");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_php_facts(&root, &files, &[".".into()], Some("laravel"), &store);
    let job = facts
        .files
        .values()
        .find(|file| file.path.ends_with("SomeJob.php"))
        .expect("job");
    assert!(job
        .queue_workers
        .iter()
        .any(|name| name == "App.Jobs.SomeJob"));
    assert!(job.queue_workers.iter().all(|name| name.contains('.')));
    let controller = facts
        .files
        .values()
        .find(|file| file.path.ends_with("UserController.php"))
        .expect("controller");
    assert!(controller
        .queue_enqueues
        .iter()
        .any(|name| name == "App.Jobs.SomeJob"));
}

#[test]
fn rust_keeps_intermediate_use_prefixes() {
    let root = fixture("rust-mods");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_rust_facts(&root, &files, &[".".into()], &store);
    let lib = facts
        .files
        .values()
        .find(|file| file.path.ends_with("lib.rs"))
        .expect("lib");
    assert!(lib.imports.iter().any(|import| import == "aaa.helper"));
    assert!(lib.imports.iter().any(|import| import == "aaa"));
}

#[test]
fn go_masks_raw_strings_and_strips_mod_comments() {
    let root = fixture("go-asynq");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_go_facts(&root, &files, &["worker".into()], &store);
    let ping = facts
        .files
        .values()
        .find(|file| file.path.ends_with("pkg/ping.go"))
        .expect("ping");
    assert!(!ping.references.iter().any(|name| name == "LegacyUser"));
    let nested = collect_go_facts(&root, &files, &[".".into(), "nested".into()], &store);
    let mail = nested
        .files
        .values()
        .find(|file| file.path.ends_with("nested/mail.go"))
        .expect("nested");
    assert_eq!(mail.module.as_deref(), Some("example.com/nested"));
}

#[test]
fn php_collects_static_require_stems() {
    let root = fixture("php-laravel");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_php_facts(&root, &files, &[".".into()], Some("laravel"), &store);
    let routes = facts
        .files
        .values()
        .find(|file| file.path.ends_with("web.php"))
        .expect("routes");
    assert!(routes.imports.iter().any(|import| import == "helpers"));
}

#[test]
fn ruby_tracks_lexical_module_namespaces() {
    let root = fixture("rails-jobs");
    let files = all_files(&root);
    let store = store_for(&files);
    let facts = collect_ruby_facts(&root, &files, &[".".into()], &store);
    assert!(facts.declarations.contains_key("Admin::Ledger"));
}

#[test]
fn rust_syntax_links_ignore_strings_and_follow_grouped_reexports() {
    let root = fixture("../rust-syntax");
    let files = all_files(&root);
    let facts = collect_rust_facts(&root, &files, &[".".into()], &store_for(&files));
    let file = |name: &str| {
        facts
            .files
            .values()
            .find(|f| f.path.ends_with(name))
            .unwrap()
    };
    assert_eq!(
        file("lib.rs").mods,
        ["actual", "bridge", "outer", "palette"]
    );
    assert_eq!(
        file("bridge.rs").imports,
        ["outer", "outer.inner", "outer.inner.Shade"]
    );
    assert!(file("bridge.rs").mods.is_empty());
    assert_eq!(file("inner.rs").imports, ["palette", "palette.Hue"]);
    assert!(file("broken.rs").mods.contains(&"actual".to_string()));
    assert_eq!(file("consumer.rs").mods, ["fragment"]);
    assert_eq!(
        file("consumer.rs").imports,
        ["contract", "palette", "stamps"]
    );
}
