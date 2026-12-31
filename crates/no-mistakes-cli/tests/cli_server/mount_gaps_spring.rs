use super::mount_gaps::{
    assert_mount_warning, assert_query_gap, omitted_warnings, plan, query, routes,
};

#[test]
fn spring_class_prefix_gaps_reach_only_affected_queries() {
    for (runner, handler, client, wrong, other, known, plain) in [
        (
            "java",
            "java/Bins.java",
            "java/src/test/java/BinsClientTest.java",
            "java/src/test/java/WrongMethodTest.java",
            "java/Other.java",
            "java/src/test/java/KnownClientTest.java",
            "java/src/test/java/PlainClientTest.java",
        ),
        (
            "kotlin",
            "kotlin/Visits.kt",
            "kotlin/src/test/kotlin/VisitsClientTest.kt",
            "kotlin/src/test/kotlin/WrongMethodTest.kt",
            "kotlin/Other.kt",
            "kotlin/src/test/kotlin/KnownClientTest.kt",
            "kotlin/src/test/kotlin/PlainClientTest.kt",
        ),
    ] {
        let line = 1;
        for queried in [handler, client] {
            assert_query_gap("controller-gaps", "dependents", queried, handler, line);
            assert_query_gap("controller-gaps", "related", queried, handler, line);
        }
        for changed in [handler, client] {
            assert_mount_warning(&plan("controller-gaps", runner, changed), handler, line);
        }
        for quiet in [wrong, other, known, plain] {
            let report = plan("controller-gaps", runner, quiet);
            assert!(omitted_warnings(&report).is_empty(), "{quiet}: {report}");
        }
    }
    let (_, warnings) = routes("controller-gaps");
    assert!(warnings.contains("java/Bins.java:1"), "{warnings}");
    assert!(warnings.contains("kotlin/Visits.kt:1"), "{warnings}");
    for quiet in [
        "java/Bins.java:7",
        "java/Bins.java:13",
        "java/Bins.java:19",
        "kotlin/Visits.kt:7",
        "kotlin/Visits.kt:13",
    ] {
        assert!(!warnings.contains(quiet), "{warnings}");
    }
}

#[test]
fn spring_bare_methods_name_handlers_without_matching_every_client() {
    for (runner, handler, client, handler_name) in [
        (
            "java",
            "java/RootOnly.java",
            "java/src/test/java/RootClientTest.java",
            "root",
        ),
        (
            "kotlin",
            "kotlin/RootOnly.kt",
            "kotlin/src/test/kotlin/RootClientTest.kt",
            "root",
        ),
    ] {
        let (deps, _) = query("controller-gaps", &["dependents", handler]);
        let diagnostic = deps["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|diagnostic| diagnostic["file"] == handler)
            .unwrap_or_else(|| panic!("{handler}: {deps}"));
        assert!(
            diagnostic["detail"].as_str().unwrap().contains(&format!(
                "Handler `{handler_name}` has no readable route suffix; its clients cannot be matched."
            )),
            "{deps}"
        );
        assert_eq!(
            diagnostic["candidates"],
            serde_json::json!([handler]),
            "{deps}"
        );
        let report = plan("controller-gaps", runner, client);
        assert!(omitted_warnings(&report).is_empty(), "{report}");
    }
    let (paths, warnings) = routes("controller-gaps");
    assert!(!paths.iter().any(|path| path == "/"), "{paths:?}");
    assert!(
        warnings.contains(
            "Handler `root` has no readable route suffix; its clients cannot be matched."
        ),
        "{warnings}"
    );
}

#[test]
fn spring_prefix_array_unknown_alternatives_keep_unprefixed_candidates() {
    for (runner, handler, client) in [
        (
            "java",
            "java/Alternative.java",
            "java/src/test/java/AlternativeClientTest.java",
        ),
        (
            "kotlin",
            "kotlin/Alternative.kt",
            "kotlin/src/test/kotlin/AlternativeClientTest.kt",
        ),
    ] {
        assert_query_gap("controller-gaps", "dependents", client, handler, 1);
        let (deps, _) = query("controller-gaps", &["dependents", client]);
        let candidates = deps["diagnostics"][0]["candidates"].as_array().unwrap();
        assert!(
            candidates.iter().any(|candidate| candidate == client),
            "{deps}"
        );
        assert_mount_warning(&plan("controller-gaps", runner, client), handler, 1);
    }
}

#[test]
fn kotlin_feign_interfaces_do_not_create_route_prefix_gaps() {
    for file in ["kotlin/Feign.kt", "kotlin/FeignDetached.kt"] {
        let (deps, _) = query("controller-gaps", &["dependents", file]);
        assert_eq!(deps["diagnostics"], serde_json::json!([]), "{deps}");
    }
    let (_, warnings) = routes("controller-gaps");
    assert!(!warnings.contains("kotlin/Feign.kt"), "{warnings}");
    assert!(!warnings.contains("kotlin/FeignDetached.kt"), "{warnings}");
}
