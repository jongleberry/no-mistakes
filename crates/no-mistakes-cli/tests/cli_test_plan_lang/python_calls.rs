use super::{assert_traced, paths, plan, selected, DEFAULT};
use crate::common::fixture;

#[test]
fn python_patch_is_a_dependency_without_a_route() {
    let root = fixture("python-9971");
    assert_traced(&root, DEFAULT, "shop/pricing.py", &["tests/test_pricing.py"]);
    assert!(paths(&root, DEFAULT, "dependents", "tests/test_pricing.py").is_empty());
}

#[test]
fn python_literal_targets_select_all_consumers() {
    let root = fixture("python-9956");
    assert_traced(&root, DEFAULT, "shop/pricing.py", &[
        "tests/test_direct.py",
        "tests/test_import_module.py",
        "tests/test_monkey.py",
        "tests/test_patch.py",
    ]);
}

#[test]
fn python_call_targets_follow_bindings_and_warn_on_computed_names() {
    let root = fixture("python-call-targets");
    let report = plan(&root, DEFAULT, "shop/cache.py", &[]);
    let consumers = paths(&root, DEFAULT, "dependents", "shop/cache.py");
    assert!(consumers.iter().all(|file| !file.ends_with("test_override.py") && !file.ends_with("test_mapping.py")));
    assert_eq!(selected(&report), ["tests/custom/prices.py", "tests/test_annotation.py", "tests/test_calls.py", "tests/test_indirect.py", "tests/test_injected_alias.py", "tests/test_join.py", "tests/test_loop.py", "tests/test_relative.py", "tests/test_retained.py"]);
    assert_eq!(report["fallback_triggered"], false);
    let warnings = report["warnings"].as_array().unwrap();
    assert!(warnings.iter().all(|w| w["file"] == "tests/test_dynamic.py"
        || w["message"].as_str().unwrap().contains("HTTP decorator receiver")), "{warnings:?}");
    for (file, handler) in [("shop/setup.py", "setup_products"), ("shop/provided.py", "factory_products"),
        ("shop/provided.py", "passed_products")] {
        assert!(warnings.iter().any(|w| w["file"] == file && w["type"] == "python-import-unresolved"
            && w["message"].as_str().unwrap().contains(handler)), "{warnings:?}");
        assert!(!paths(&root, DEFAULT, "dependents", file).contains(&"tests/test_api.py".to_owned()));
    }
    assert_eq!(warnings.iter().filter(|w| w["message"].as_str().unwrap().contains("importlib.import_module")).count(), 2);
    assert!(warnings.iter().any(|w| w["message"].as_str().unwrap().contains("isolated")), "{warnings:?}");
    for api in ["importlib.import_module", "unittest.mock.patch", "monkeypatch.delattr"] {
        assert!(warnings.iter().any(|w| w["type"] == "python-import-unresolved"
            && w["message"].as_str().unwrap().contains(api)), "{warnings:?}");
    }
    assert!(paths(&root, DEFAULT, "dependents", "tests/test_other.py").is_empty());
    assert_traced(&root, DEFAULT, "shop/api.py", &["tests/test_api.py"]);
    assert_traced(&root, DEFAULT, "shop/copied.py", &["tests/test_api.py"]);
    assert_traced(&root, DEFAULT, "shop/wildcard.py", &["tests/test_api.py"]);
    assert_traced(&root, DEFAULT, "shop/factory.py", &["tests/test_api.py"]);
    assert_traced(&root, DEFAULT, "shop/views.py", &["tests/test_api.py"]);
    assert_traced(&root, DEFAULT, "shop/combined.py", &["tests/test_api.py"]);
}

#[test]
fn python_mock_target_runs_parent_initializer() {
    let root = fixture("python-9956").with_file_name("initializers");
    let test = "tests/test_price.py";
    assert_traced(&root, DEFAULT, "shop/__init__.py", &[test]);
    assert_eq!(
        paths(&root, DEFAULT, "dependencies", test),
        ["shop/__init__.py", "shop/pricing.py"]
    );
}

#[test]
fn python_patch_provenance_selects_only_verified_consumers() {
    let root = fixture("python-10073");
    let report = plan(&root, DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), [
        "tests/test_alias.py",
        "tests/test_anchor.py",
        "tests/test_context.py",
        "tests/test_export.py",
        "tests/test_forward.py",
        "tests/test_forward_context.py",
        "tests/test_helper.py",
        "tests/test_helper_context.py",
        "tests/test_keyword.py",
        "tests/test_named.py",
        "tests/test_nested.py",
        "tests/test_nested_context.py",
        "tests/test_nested_keyword.py",
        "tests/test_nested_set.py",
        "tests/test_qualified.py",
        "tests/test_triple_context.py",
    ]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 18, "{warnings:?}");
    assert!(warnings.iter().all(|w| w["type"] == "python-import-unresolved"));
    for (case, method) in [
        ("helper_context", "setattr"),
        ("forward_context", "setattr"),
        ("nested_set", "setattr"),
        ("nested_keyword", "setattr"),
        ("nested_context", "delattr"),
        ("triple_context", "setattr"),
    ] {
        let file = format!("tests/test_{case}.py");
        for detail in [format!("module shop.missing_{case}."), format!("computed monkeypatch.{method}")] {
            assert!(warnings.iter().any(|w| w["file"] == file
                && w["message"].as_str().unwrap().contains(&detail)), "{file}: {warnings:?}");
        }
    }
    for detail in ["monkeypatch.setattr target on line 3", "monkeypatch.setattr target on line 7",
        "module shop.missing.", "module regular.missing.", "unittest.mock.patch", "monkeypatch.delattr target on line 32"] {
        assert!(warnings.iter().any(|w| w["file"] == "tests/test_dynamic.py" && w["message"].as_str().unwrap().contains(detail)), "{warnings:?}");
    }
}

#[test]
fn conditional_python_strings_keep_the_level_consumer_without_import_warnings() {
    let root = fixture("python-10073");
    let report = plan(&root, DEFAULT, "settings.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), ["tests/test_settings.py"]);
    let warnings = report["warnings"].as_array().unwrap();
    assert!(!warnings.iter().any(|warning| warning["file"] == "settings.py"), "{warnings:?}");
}

#[test]
fn python_external_patch_targets_are_quiet() {
    let root = fixture("python-10073");
    let report = plan(&root, DEFAULT, "tests/test_external.py", &[]);
    let warnings = report["warnings"].as_array().unwrap();
    assert!(!warnings.iter().any(|warning| warning["file"] == "tests/test_external.py"), "{warnings:?}");
}

#[test]
fn python_patch_transfers_follow_visible_helpers_and_contexts() {
    let root = fixture("python-10073").with_file_name("guards");
    let report = plan(&root, DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), [
        "tests/test_anchor.py",
        "tests/test_facade.py",
        "tests/test_retained.py",
        "tests/test_same.py",
    ]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["file"], "helpers.py");
    assert!(warnings[0]["message"].as_str().unwrap().contains("computed monkeypatch.delattr"));
}

#[test]
fn python_patch_warnings_require_local_roots_and_distinguish_literals() {
    let root = fixture("python-10073").with_file_name("locations");
    let report = plan(&root, DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), ["tests/test_anchor.py"]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["type"], "python-import-unresolved");
    assert_eq!(warnings[0]["file"], "tests/test_targets.py");
    assert!(warnings[0]["message"].as_str().unwrap().contains("module shop.missing."));
}

#[test]
fn python_patch_ignores_modules_under_tests_and_in_another_service() {
    let root = fixture("python-10073").with_file_name("services");
    let report = plan(&root, DEFAULT, "app/shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), ["app/tests/test_anchor.py"]);
    assert!(report["warnings"].as_array().unwrap().is_empty(), "{report:?}");
}

fn patch_target_cases(prefix: &str) -> [(&'static str, String); 7] {
    [
        ("test_monkeypatch.py", format!("{prefix}_monkeypatch")),
        ("conftest.py", format!("{prefix}_fixture")),
        ("test_context.py", format!("{prefix}_context")),
        ("test_class_context.py", format!("{prefix}_class_context")),
        ("test_helper.py", format!("{prefix}_helper")),
        ("test_export.py", format!("{prefix}_reexport")),
        ("test_direct.py", format!("{prefix}_direct")),
    ]
}

#[test]
fn python_patch_warnings_keep_real_unconfigured_candidates() {
    let root = fixture("python-10073").with_file_name("unconfigured");
    let report = plan(&root, DEFAULT, "support.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 14, "{warnings:?}");
    for (test, shop) in patch_target_cases("shop") {
        let file = format!("backend/tests/{test}");
        let lib = shop.replace("shop_", "lib_");
        for (module, folder) in [(shop, "backend"), (lib, "libs")] {
            let detail = format!("`{module}` is in `{folder}`");
            assert!(warnings.iter().any(|warning| warning["file"] == file
                && warning["message"].as_str().unwrap().contains(&detail)), "{file} {detail}: {warnings:?}");
        }
    }
}

#[test]
fn python_patch_warnings_keep_bare_module_candidates() {
    let root = fixture("python-10073").with_file_name("bare");
    let report = plan(&root, DEFAULT, "app/support.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 7, "{warnings:?}");
    for (test, redis) in patch_target_cases("redis") {
        let file = format!("app/tests/{test}");
        let detail = format!("`{redis}` can be `app/{redis}.py` or a library");
        assert!(warnings.iter().any(|warning| warning["file"] == file
            && warning["message"].as_str().unwrap().contains(&detail)), "{file} {detail}: {warnings:?}");
    }
}

#[test]
fn python_patch_warnings_keep_ambiguous_candidates() {
    let root = fixture("python-10073").with_file_name("ambiguous");
    let report = plan(&root, DEFAULT, "app/support.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 7, "{warnings:?}");
    for (test, shop) in patch_target_cases("shop") {
        let file = format!("app/tests/{test}");
        let detail = format!("`{shop}.pricing` matches `one/{shop}/pricing.py` and `two/{shop}/pricing.py`");
        assert!(warnings.iter().any(|warning| warning["file"] == file
            && warning["message"].as_str().unwrap().contains(&detail)), "{file} {detail}: {warnings:?}");
    }
}

#[test]
fn python_pytest_mock_tracks_only_injected_receivers() {
    let root = fixture("python-10126");
    let changed = "luma/rates.py";
    let expected = [
        "tests/test_class.py", "tests/test_control.py", "tests/test_dict.py",
        "tests/test_fixture.py", "tests/test_forward.py", "tests/test_literal.py",
        "tests/test_module.py", "tests/test_multiple.py", "tests/test_object.py",
        "tests/test_package.py", "tests/test_patch.py", "tests/test_session.py",
    ];
    assert_traced(&root, DEFAULT, changed, &expected);
    assert_eq!(paths(&root, DEFAULT, "dependents", changed), expected);
    assert!(paths(&root, DEFAULT, "dependencies", "tests/test_forward.py")
        .contains(&changed.to_owned()));
}

#[test]
fn python_pytest_mock_warns_per_file() {
    let root = fixture("python-10126");
    let report = plan(&root, DEFAULT, "luma/rates.py", &[]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    for (file, detail) in [
        ("tests/test_first.py", "luma.gone"),
        ("tests/test_second.py", "luma.gone"),
        ("tests/test_computed.py", "computed unittest.mock.patch.dict"),
        ("tests/test_unknown.py", "computed mocker.patch"),
    ] {
        assert!(warnings.iter().any(|w| w["file"] == file && w["type"] == "python-import-unresolved"
            && w["message"].as_str().unwrap().contains(detail)), "{warnings:?}");
    }
}

#[test]
fn python_pytest_mock_resolves_upstream_and_imported_fixtures() {
    let extension = fixture("python-10126").with_file_name("extension");
    assert_eq!(paths(&extension, DEFAULT, "dependents", "luma/rates.py"),
        ["tests/extended/conftest.py", "tests/extended/test_extend.py"]);
    let report = plan(&extension, DEFAULT, "luma/rates.py", &[]);
    assert_eq!(selected(&report), ["tests/extended/test_extend.py"]);
    let root = fixture("python-10126").with_file_name("review");
    assert_traced(&root, DEFAULT, "luma/rates.py", &[
        "tests/test_namespace.py", "tests/test_replacement.py",
    ]);
    let report = plan(&root, DEFAULT, "luma/rates.py", &[]);
    assert!(report["warnings"].as_array().unwrap().iter().any(|w|
        w["file"] == "luma/test_bare.py" && w["message"].as_str().unwrap().contains("or a library")));
}

#[test]
fn python_patch_receivers_follow_fixtures_and_bound_methods() {
    let root = fixture("python-10185");
    let report = plan(&root, DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    let mut expected = vec!["tests/test_anchor.py".to_owned(), "tests/test_direct.py".to_owned()];
    for receiver in ["mocker", "monkeypatch"] {
        for form in ["alias", "fixture", "imported", "local", "local_fixture", "return",
            "self", "yield"] {
            expected.push(format!("tests/test_{receiver}_{form}.py"));
        }
    }
    for form in ["alias", "local_fixture", "self"] {
        for operation in ["dict", "multiple", "object_import", "spy_import"] {
            expected.push(format!("tests/test_mocker_{form}_{operation}.py"));
        }
    }
    expected.sort();
    assert_eq!(selected(&report), expected);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 12, "{warnings:?}");
    for form in ["alias", "local_fixture", "self"] {
        for (case, api) in [
            ("mocker", "mocker.patch"), ("monkeypatch", "monkeypatch.delattr"),
            ("mocker", "mocker.spy"), ("mocker", "mocker.patch.object"),
        ] {
            let suffix = match api {
                "mocker.spy" => "spy",
                "mocker.patch.object" => "object",
                _ => "unknown",
            };
            let file = format!("tests/test_{case}_{form}_{suffix}.py");
            assert!(warnings.iter().any(|w| w["file"] == file && w["type"] == "python-import-unresolved"
                && w["message"].as_str().unwrap().contains(&format!("computed {api} target"))), "{file}");
        }
    }
}

#[test]
fn python_patch_receivers_respect_fixture_scopes_and_teardown() {
    let root = fixture("python-10221");
    let report = plan(&root, DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), [
        "tests/test_anchor.py",
        "tests/test_class.py",
        "tests/test_context.py",
        "tests/test_control.py",
        "tests/test_diamond.py",
        "tests/test_inherited.py",
        "tests/test_module.py",
        "tests/test_teardown.py",
        "tests/test_try.py",
    ]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["file"], "tests/test_uncertain.py");
    assert_eq!(warnings[0]["type"], "python-import-unresolved");
    assert!(warnings[0]["message"].as_str().unwrap().contains("possible mocker receiver"));
}

#[test]
fn python_patch_receivers_follow_requesting_class_and_factory_evidence() {
    let report = plan(&fixture("python-10234"), DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), [
        "tests/sub/test_chain.py",
        "tests/test_anchor.py",
        "tests/test_assigned.py",
        "tests/test_conftest.py",
        "tests/test_context.py",
        "tests/test_control.py",
        "tests/test_direct.py",
        "tests/test_dotted_fixture.py",
        "tests/test_dotted_stored.py",
        "tests/test_inherited.py",
        "tests/test_module.py",
        "tests/test_standard.py",
    ]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    for (file, receiver) in [
        ("tests/test_factory.py", "mocker"),
        ("tests/test_factory_stored.py", "monkeypatch"),
        ("tests/test_nested.py", "mocker"),
    ] {
        assert!(warnings.iter().any(|w| w["file"] == file
            && w["type"] == "python-import-unresolved"
            && w["message"].as_str().unwrap().contains(&format!("possible {receiver} receiver"))), "{warnings:?}");
    }
}

#[test]
fn python_stored_extensions_and_imported_factory_receivers() {
    let report = plan(&fixture("python-10235"), DEFAULT, "shop/pricing.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(selected(&report), [
        "tests/test_anchor.py",
        "tests/test_control.py",
        "tests/test_stored_mocker.py",
        "tests/test_stored_monkeypatch.py",
    ]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    for file in ["tests/test_imported_base.py", "tests/test_imported_factory.py"] {
        for receiver in ["mocker", "monkeypatch"] {
            assert!(warnings.iter().any(|w| w["file"] == file
                && w["type"] == "python-import-unresolved"
                && w["message"].as_str().unwrap().contains(&format!("possible {receiver} receiver"))), "{warnings:?}");
        }
    }
}
