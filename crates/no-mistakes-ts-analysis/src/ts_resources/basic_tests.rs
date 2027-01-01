use super::paths::decode_module_url_path;
use super::tests::facts;
use super::{ResourceCallKind, ResourceDiagnosticKind, ResourcePathBase};

#[test]
fn extracts_bound_fs_glob_and_url_calls() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-bindings.ts"
    ));
    assert_eq!(facts.calls.len(), 7);
    assert_eq!(facts.calls[0].kind, ResourceCallKind::ReadFile);
    assert_eq!(facts.calls[1].kind, ResourceCallKind::ReadFileSync);
    assert_eq!(facts.calls[2].kind, ResourceCallKind::ReadDirectory);
    assert_eq!(facts.calls[3].kind, ResourceCallKind::Glob);
    assert_eq!(facts.calls[3].cwd.as_ref().unwrap().value, "src");
    assert_eq!(facts.calls[6].path.base, ResourcePathBase::SourceModule);
}

#[test]
fn supports_require_aliases_and_rejects_dynamic_calls() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-dynamic.ts"
    ));
    assert_eq!(facts.calls.len(), 1);
    assert_eq!(facts.calls[0].kind, ResourceCallKind::ReadDirectory);
    assert_eq!(facts.diagnostics.len(), 2);
    assert_eq!(
        facts.diagnostics[0].kind,
        ResourceDiagnosticKind::DynamicPath
    );
    assert_eq!(
        facts.diagnostics[1].kind,
        ResourceDiagnosticKind::DynamicCwd
    );
}

#[test]
fn ignores_shadowed_and_reassigned_bindings() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-shadowed.ts"
    ));
    assert!(facts.calls.is_empty());
}

#[test]
fn module_url_paths_decode_but_reject_encoded_separators() {
    assert_eq!(
        decode_module_url_path("plain.json"),
        Some("plain.json".into())
    );
    assert_eq!(
        decode_module_url_path("./data%20file.json"),
        Some("./data file.json".into())
    );
    assert_eq!(
        decode_module_url_path("./lower%ab.json?ignored#fragment"),
        None
    );
    assert_eq!(decode_module_url_path("./upper%AB.json"), None);
    assert_eq!(decode_module_url_path("./nested%2Ffile.json"), None);
    assert_eq!(decode_module_url_path("./bad%2.json"), None);
    assert_eq!(decode_module_url_path("//example.test/data.json"), None);
    assert_eq!(decode_module_url_path("file:data.json"), None);
    assert_eq!(decode_module_url_path("C:data.json"), None);
    assert_eq!(
        decode_module_url_path("https://example.test/data.json"),
        None
    );
}

#[test]
fn unnamed_default_function_uses_the_default_scope() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-unnamed-default.ts"
    ));
    assert_eq!(facts.calls.len(), 1);
    assert_eq!(facts.calls[0].path.value, "unnamed-default.json");
    assert_eq!(facts.calls[0].function_scope.as_deref(), Some("default"));
}

#[test]
fn parenthesized_default_functions_keep_the_default_scope() {
    for (source, path) in [
        (
            include_str!(
                "../../../../fixtures/test-plan/resource-impact/extractor-parenthesized-default-arrow.ts"
            ),
            "parenthesized-default-arrow.json",
        ),
        (
            include_str!(
                "../../../../fixtures/test-plan/resource-impact/extractor-parenthesized-default-function.ts"
            ),
            "parenthesized-default-function.json",
        ),
    ] {
        let facts = facts(source);
        assert_eq!(facts.calls.len(), 1, "{path}");
        assert_eq!(facts.calls[0].path.value, path);
        assert_eq!(facts.calls[0].function_scope.as_deref(), Some("default"));
    }
}

#[test]
fn node_scripts_require_a_bound_launcher_and_static_first_argument() {
    let facts = facts(include_str!(
        "../../../../fixtures/test-plan/node-script-bindings.ts"
    ));
    let paths = facts.calls.iter().map(|call| call.path.value.as_str());
    assert_eq!(
        paths.collect::<Vec<_>>(),
        ["./tools/run.mts", "./second.js"]
    );
    assert!(facts.diagnostics.is_empty());
}

#[test]
fn node_scripts_use_bound_directory_helpers_for_exported_constants() {
    let facts = facts(include_str!(
        "../../../../test-cases/codebase-analysis/launch-scope/fixture/exported.mts"
    ));
    let paths = facts.calls.iter().map(|call| call.path.value.as_str());
    assert_eq!(paths.collect::<Vec<_>>(), ["./direct.mts"]);
}

#[test]
fn module_file_reads_keep_literal_calls_and_warn_for_mixed_arguments() {
    let result = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-file-bases.ts"
    ));
    let paths: Vec<_> = result
        .calls
        .iter()
        .filter(|call| call.kind == ResourceCallKind::ReadFileSync)
        .map(|call| {
            assert_eq!(call.path.base, ResourcePathBase::SourceModule);
            (call.line, call.path.value.as_str())
        })
        .collect();
    assert_eq!(
        paths,
        [
            (6, "../print lab/inks/blue.txt"),
            (6, "../print lab/inks/red.txt"),
            (11, "../print lab/notes%20raw.txt"),
            (13, "../print lab/labels/label.txt"),
            (14, "../print lab/paper.txt"),
        ]
    );
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].line, 6);
    assert_eq!(
        result.diagnostics[0].function_scope.as_deref(),
        Some("fetchInk")
    );
}

#[test]
fn module_file_reads_reject_unknown_bases_and_replaced_parameters() {
    let result = facts(include_str!(
        "../../../../fixtures/test-plan/resource-impact/extractor-unknown-bases.ts"
    ));
    assert!(result
        .calls
        .iter()
        .all(|call| call.kind == ResourceCallKind::ModuleUrl));
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|d| d.line)
            .collect::<Vec<_>>(),
        [9, 10, 11, 12, 13, 14, 15, 16, 20, 25]
    );
}

#[test]
fn root_reader_keeps_literal_arguments_and_warns_for_unknown_calls() {
    for (source, unknown) in [
        (
            include_str!("../../../../fixtures/test-plan/root-reader/reader.test.ts"),
            false,
        ),
        (
            include_str!("../../../../fixtures/test-plan/root-reader/settings.cjs"),
            true,
        ),
    ] {
        let result = facts(source);
        assert_eq!(result.calls.len(), 1);
        let read = &result.calls[0];
        assert_eq!(read.path.base, ResourcePathBase::AnalysisRoot);
        assert_eq!(read.path.value, "assets/count.tf");
        assert_eq!(result.diagnostics.len(), usize::from(unknown));
        if unknown {
            assert_eq!(
                result.diagnostics[0].kind,
                ResourceDiagnosticKind::DynamicPath
            );
        }
    }
}

#[test]
fn reader_arguments_follow_bindings_and_parameter_positions() {
    let result = facts(include_str!(
        "../../../../fixtures/test-plan/root-reader/variations.test.ts"
    ));
    let paths: Vec<_> = result
        .calls
        .iter()
        .map(|r| (r.line, r.path.value.as_str()))
        .collect();
    // Reachability drops the uncalled function's literal read after extraction.
    assert_eq!(
        paths,
        [
            (4, "assets/published.tf"),
            (5, "assets/second.tf"),
            (6, "assets/constant.tf"),
            (18, "assets/ignored.tf"),
        ]
    );
    let warnings: Vec<_> = result
        .diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d.kind, ResourceDiagnosticKind::DynamicPath);
            d.line
        })
        .collect();
    assert_eq!(warnings, [4, 6, 12]);
}
