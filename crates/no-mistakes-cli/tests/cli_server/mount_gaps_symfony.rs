use super::mount_gaps::{
    assert_mount_warning, assert_query_gap, omitted_warnings, plan, query, routes,
};

#[test]
fn symfony_import_prefix_gaps_use_the_registration_position() {
    for (handler, client, source, line) in [
        (
            "php/src/Attribute/Store.php",
            "php/tests/AttributeClientTest.php",
            "php/config/routes.yaml",
            1,
        ),
        (
            "php/src/Annotation/Legacy.php",
            "php/tests/AnnotationClientTest.php",
            "php/config/routes.yaml",
            5,
        ),
        (
            "php/src/Dynamic/Ping.php",
            "php/tests/DynamicClientTest.php",
            "php/config/routes/extra.php",
            3,
        ),
    ] {
        for queried in [handler, client] {
            assert_query_gap("controller-gaps", "dependents", queried, source, line);
            assert_query_gap("controller-gaps", "related", queried, source, line);
        }
        for changed in [handler, client] {
            assert_mount_warning(&plan("controller-gaps", "php", changed), source, line);
        }
    }
    for quiet in [
        "php/src/Util/Calculator.php",
        "php/src/Known/Status.php",
        "php/src/Plain/Plain.php",
        "php/tests/WrongMethodTest.php",
        "php/tests/KnownClientTest.php",
        "php/tests/PlainClientTest.php",
    ] {
        let report = plan("controller-gaps", "php", quiet);
        assert!(omitted_warnings(&report).is_empty(), "{quiet}: {report}");
    }
    let (_, warnings) = routes("controller-gaps");
    for expected in [
        "php/config/routes.yaml:1",
        "php/config/routes.yaml:5",
        "php/config/routes/extra.php:3",
    ] {
        assert!(warnings.contains(expected), "{warnings}");
    }
}

#[test]
fn unparsable_symfony_yaml_warns_for_possible_handlers_and_suffix_clients() {
    let source = "php/config/routes.yaml";
    let handler = "php/src/Controller/Broken.php";
    let client = "php/tests/BrokenClientTest.php";
    for queried in [handler, client] {
        assert_query_gap("symfony-broken-yaml", "dependents", queried, source, 2);
    }
    for changed in [handler, client, source] {
        assert_mount_warning(&plan("symfony-broken-yaml", "php", changed), source, 2);
    }
    for quiet in [
        "php/src/Util/Calculator.php",
        "php/tests/WrongMethodTest.php",
    ] {
        let report = plan("symfony-broken-yaml", "php", quiet);
        assert!(omitted_warnings(&report).is_empty(), "{quiet}: {report}");
    }
}

#[test]
fn unreadable_symfony_php_resources_warn_and_keep_local_routes() {
    let fixture = "php-resource-gaps";
    let handler = "php/src/Local/Ping.php";
    let client = "php/tests/LocalClientTest.php";
    let expected = [
        ("php/config/routes/computed.php", 2),
        ("php/config/routes/map.php", 2),
        ("php/config/routes/config-map.php", 2),
        ("php/config/routes/untyped.yaml", 1),
    ];
    let (paths, warnings) = routes(fixture);
    assert_eq!(paths, ["/local/ping"]);
    for (file, line) in expected {
        assert!(warnings.contains(&format!("{file}:{line}")), "{warnings}");
    }
    for queried in [handler, client] {
        let (deps, _) = query(fixture, &["dependents", queried]);
        let diagnostics = deps["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), expected.len(), "{deps}");
        for (file, line) in expected {
            assert!(
                diagnostics.iter().any(|diagnostic| {
                    diagnostic["kind"] == "omitted-server-route"
                        && diagnostic["file"] == file
                        && diagnostic["line"] == line
                }),
                "{deps}"
            );
        }
    }
    for changed in [handler, client] {
        let report = plan(fixture, "php", changed);
        let warnings = omitted_warnings(&report);
        assert_eq!(warnings.len(), expected.len(), "{changed}: {report}");
        for (file, line) in expected {
            assert!(
                warnings
                    .iter()
                    .any(|warning| warning["file"] == file && warning["line"] == line),
                "{changed}: {report}"
            );
        }
    }
    for quiet in [
        "php/src/Plain/Plain.php",
        "php/tests/WrongMethodTest.php",
        "php/tests/PlainClientTest.php",
    ] {
        let report = plan(fixture, "php", quiet);
        assert!(omitted_warnings(&report).is_empty(), "{quiet}: {report}");
    }
}

#[test]
fn unresolved_symfony_application_inheritance_warns_without_vendor_bases() {
    let fixture = "php-inheritance-gaps";
    for (handler, line) in [
        ("php/src/MissingParent.php", 4),
        ("php/src/MissingTraitUser.php", 4),
        ("php/src/SharedParent.php", 5),
    ] {
        assert_query_gap(fixture, "dependents", handler, handler, line);
        assert_query_gap(fixture, "related", handler, handler, line);
        assert_mount_warning(&plan(fixture, "php", handler), handler, line);
    }
    let (vendor, _) = query(fixture, &["dependents", "php/src/Vendor.php"]);
    assert_eq!(vendor["diagnostics"], serde_json::json!([]), "{vendor}");
    for quiet in [
        "php/src/Vendor.php",
        "php/tests/ParentClientTest.php",
        "php/tests/TraitClientTest.php",
        "php/tests/VendorClientTest.php",
    ] {
        let report = plan(fixture, "php", quiet);
        assert!(omitted_warnings(&report).is_empty(), "{quiet}: {report}");
    }
    let (_, warnings) = routes(fixture);
    for expected in [
        "php/src/MissingParent.php:4",
        "php/src/MissingTraitUser.php:4",
        "php/src/SharedParent.php:5",
    ] {
        assert!(warnings.contains(expected), "{warnings}");
    }
    assert!(!warnings.contains("php/src/Vendor.php"), "{warnings}");
}

#[test]
fn symfony_loader_gaps_survive_controller_route_filters() {
    let fixture = "symfony-filtered-gap";
    let handler = "php/src/Attribute/Store.php";
    let client = "php/tests/AttributeClientTest.php";
    let source = "php/config/routes.yaml";
    let (paths, warnings) = routes(fixture);
    assert_eq!(paths, ["/store/bins"]);
    assert!(warnings.contains("php/config/routes.yaml:1"), "{warnings}");
    for queried in [handler, client] {
        assert_query_gap(fixture, "dependents", queried, source, 1);
    }
    assert_mount_warning(&plan(fixture, "php", client), source, 1);

    let root = format!(
        "{}/../../fixtures/server-routes/mount-prefixes/controller-gaps",
        env!("CARGO_MANIFEST_DIR")
    );
    let output = super::run(&[
        "server",
        "--root",
        &root,
        "--filter",
        "php/src/**",
        "--json",
        "routes",
    ]);
    let warnings = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{warnings}");
    assert!(warnings.contains("php/config/routes.yaml:1"), "{warnings}");
}

#[test]
fn unresolved_symfony_class_level_routes_warn_for_handlers_and_suffix_clients() {
    let fixture = "php-class-gaps";
    let handler = "php/src/Controller/Status.php";
    let client = "php/tests/StatusClientTest.php";
    for queried in [handler, client] {
        assert_query_gap(fixture, "dependents", queried, handler, 4);
        assert_query_gap(fixture, "related", queried, handler, 4);
    }
    for changed in [handler, client] {
        assert_mount_warning(&plan(fixture, "php", changed), handler, 4);
    }
    let (deps, _) = query(fixture, &["dependents", handler]);
    let candidates = deps["diagnostics"][0]["candidates"].as_array().unwrap();
    for expected in [handler, client] {
        assert!(
            candidates.iter().any(|candidate| candidate == expected),
            "{deps}"
        );
    }
}
