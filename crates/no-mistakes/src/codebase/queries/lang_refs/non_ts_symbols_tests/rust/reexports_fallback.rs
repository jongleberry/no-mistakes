use super::super::super::call_val;
use super::{caller_files, fixture, has_caller, has_export, impact_val};

#[test]
fn rust_unresolved_reexports_keep_source_module_fallback() {
    let root = fixture("rust-macro-module-reexports");

    let sys_open = impact_val(&root, "src/sys.rs", "open");
    assert!(has_export(
        &sys_open,
        "src/lib.rs",
        "open_handle",
        "re-export"
    ));
    assert!(has_caller(&sys_open, "src/lib.rs", 1));
    assert!(has_caller(&sys_open, "src/caller.rs", 2));

    let mac_open = impact_val(&root, "src/mac_sys.rs", "open");
    assert!(has_export(
        &mac_open,
        "src/lib.rs",
        "mac_open_handle",
        "re-export"
    ));
    assert!(has_caller(&mac_open, "src/lib.rs", 1));
    assert!(has_caller(&mac_open, "src/caller.rs", 2));

    let mac_close = impact_val(&root, "src/mac_sys.rs", "close");
    assert!(has_export(
        &mac_close,
        "src/lib.rs",
        "mac_close_handle",
        "re-export"
    ));
    assert!(has_caller(&mac_close, "src/lib.rs", 1));
    assert!(has_caller(&mac_close, "src/caller.rs", 2));

    let view = super::super::super::super::load::prepare_file(
        std::path::Path::new("src/lib.rs"),
        Some(&root),
        None,
    )
    .unwrap()
    .unwrap();
    let super::super::super::super::view::Facts::Lang(collected, project, _) = &view.facts else {
        panic!("expected rust facts");
    };
    let lib_file = project(collected).files.get(&view.abs_file).unwrap();
    for name in [
        "mac_open_handle",
        "mac_close_handle",
        "ping_handle",
        "extra_handle",
    ] {
        let alias = lib_file
            .re_exports
            .iter()
            .find(|item| item.exported == name)
            .unwrap_or_else(|| panic!("missing re-export {name}"));
        assert!(
            !alias.resolved && alias.source_paths.is_empty(),
            "expected {name} to stay unresolved, got {alias:?}"
        );
    }

    let probe = impact_val(&root, "src/mac_facade/hidden.rs", "probe");
    assert!(has_export(
        &probe,
        "src/mac_facade.rs",
        "probe",
        "re-export"
    ));
    assert!(has_export(
        &probe,
        "src/lib.rs",
        "mac_probe_handle",
        "re-export"
    ));
    assert!(has_caller(&probe, "src/mac_facade.rs", 1));
    assert!(has_caller(&probe, "src/lib.rs", 1));
    assert!(has_caller(&probe, "src/caller.rs", 3));

    let extra = impact_val(&root, "src/plain.rs", "extra");
    assert!(has_export(
        &extra,
        "src/lib.rs",
        "extra_handle",
        "re-export"
    ));
    assert!(has_caller(&extra, "src/lib.rs", 1));
    assert!(has_caller(&extra, "src/caller.rs", 2));

    let twin = impact_val(&root, "src/twin.rs", "open");
    assert_eq!(twin["exports"].as_array().unwrap().len(), 1);
    assert!(has_export(&twin, "src/twin.rs", "open", "function"));
    assert!(!caller_files(&twin["productionCallers"]).contains(&"src/caller.rs"));
}

#[test]
fn rust_2015_dependency_links_resolve_root_modules() {
    let root = fixture("rust-2015-dependency-links");
    let greet_calls = call_val(&root, "src/helper.rs", "greet");
    assert_eq!(
        caller_files(&greet_calls["callSites"]),
        vec!["src/nested.rs"]
    );
    let ping_calls = call_val(&root, "src/root_only.rs", "ping");
    assert_eq!(
        caller_files(&ping_calls["callSites"]),
        vec!["src/nested.rs"]
    );
}
