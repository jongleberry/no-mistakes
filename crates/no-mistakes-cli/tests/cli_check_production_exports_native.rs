use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_with_env, rules_path};

#[test]
fn production_exports_local_enum_glob_variant_conditions() {
    let case = |name| {
        let root = rules_path(
            "production-exports-only-used-by-tests",
            &format!("fixture/native/{name}"),
            ".",
        );
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    };
    assert_saved_fixture(
        "production_exports_enum_variant_conditions",
        &[
            case("enum-cfg-attr"),
            case("enum-cfg-test"),
            case("enum-plain"),
            case("enum-derive"),
            case("enum-conditional-derive"),
            case("enum-conditional-cfg"),
            case("enum-metadata"),
        ],
    );
}

#[test]
fn production_exports_local_enum_glob_snapshot() {
    let enum_glob = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/enum-glob",
        ".",
    );
    assert_saved_fixture(
        "production_exports_local_enum_glob",
        &[(
            "rust",
            enum_glob.clone(),
            enum_glob.join(".no-mistakes.yml"),
        )],
    );
}

#[test]
fn production_exports_native_check_json_snapshot() {
    let rust_root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/rust",
        ".",
    );
    let csharp_root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/csharp",
        ".",
    );
    let swift_root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/swift",
        ".",
    );
    let broken_root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/broken",
        ".",
    );
    let edge_rust = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust",
        ".",
    );
    let edge_csharp = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/csharp",
        ".",
    );
    let edge_swift = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/swift",
        ".",
    );
    let edge_csharp_broken_friend = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/csharp-broken-friend",
        ".",
    );
    let edge_swift_broken_testable = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/swift-broken-testable",
        ".",
    );
    let edge_rust_lib_and_bin = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-lib-and-bin",
        ".",
    );
    let edge_rust_unresolved_reexport = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-unresolved-reexport",
        ".",
    );
    let edge_rust_same_file_modules = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-same-file-modules",
        ".",
    );
    let edge_rust_r9 = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-r9",
        ".",
    );
    let edge_rust_item_macro = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-item-macro",
        ".",
    );
    let edge_csharp_namespace_alias = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/csharp-namespace-alias",
        ".",
    );
    let edge_swift_r9 = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/swift-r9",
        ".",
    );
    let edge_csharp_r30063 = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/csharp-r30063",
        ".",
    );
    let edge_rust_r30063 = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-r30063",
        ".",
    );
    let edge_swift_r30063 = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/swift-r30063",
        ".",
    );
    let edge_rust_r30063_roots = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-r30063-roots",
        ".",
    );
    let edge_swift_binding_order = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/swift-binding-order",
        ".",
    );
    let edge_rust_shared_target_mods = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-shared-target-mods",
        ".",
    );
    let edge_rust_cfg_name_value = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-cfg-name-value",
        ".",
    );
    let edge_rust_pub_in_super = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-pub-in-super",
        ".",
    );
    let edge_csharp_compile_remove = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/csharp-compile-remove",
        ".",
    );
    let edge_rust_file_level_test_uses = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-file-level-test-uses",
        ".",
    );
    let edge_rust_glob_shadowing = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-glob-shadowing",
        ".",
    );
    let edge_rust_glob_barrel_and_namespaces = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-glob-barrel-and-namespaces",
        ".",
    );
    let edge_rust_glob_diamond_chain = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-glob-diamond-chain",
        ".",
    );
    let edge_rust_glob_consts_and_patterns = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-glob-consts-and-patterns",
        ".",
    );
    let edge_rust_glob_cfg_and_fn_mod = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-glob-cfg-and-fn-mod",
        ".",
    );
    super::check_json_snapshot::assert_saved_fixture_checked(
        "production_exports_native",
        &[
            (
                "rust_default",
                rust_root.clone(),
                rust_root.join("default.yml"),
            ),
            (
                "rust_ignore_in_file",
                rust_root.clone(),
                rust_root.join("ignore-in-file.yml"),
            ),
            (
                "csharp_default",
                csharp_root.clone(),
                csharp_root.join("default.yml"),
            ),
            (
                "csharp_ignore_in_file",
                csharp_root.clone(),
                csharp_root.join("ignore-in-file.yml"),
            ),
            (
                "swift_default",
                swift_root.clone(),
                swift_root.join("default.yml"),
            ),
            (
                "swift_ignore_in_file",
                swift_root.clone(),
                swift_root.join("ignore-in-file.yml"),
            ),
            (
                "broken_report",
                broken_root.clone(),
                broken_root.join("report.yml"),
            ),
            (
                "broken_advise",
                broken_root.clone(),
                broken_root.join("advise.yml"),
            ),
            (
                "edge_rust",
                edge_rust.clone(),
                edge_rust.join("default.yml"),
            ),
            (
                "edge_rust_lib_and_bin",
                edge_rust_lib_and_bin.clone(),
                edge_rust_lib_and_bin.join("default.yml"),
            ),
            (
                "edge_rust_unresolved_reexport",
                edge_rust_unresolved_reexport.clone(),
                edge_rust_unresolved_reexport.join("default.yml"),
            ),
            (
                "edge_rust_same_file_modules",
                edge_rust_same_file_modules.clone(),
                edge_rust_same_file_modules.join("default.yml"),
            ),
            (
                "edge_csharp",
                edge_csharp.clone(),
                edge_csharp.join("default.yml"),
            ),
            (
                "edge_swift",
                edge_swift.clone(),
                edge_swift.join("default.yml"),
            ),
            (
                "edge_csharp_broken_friend",
                edge_csharp_broken_friend.clone(),
                edge_csharp_broken_friend.join("default.yml"),
            ),
            (
                "edge_swift_broken_testable",
                edge_swift_broken_testable.clone(),
                edge_swift_broken_testable.join("default.yml"),
            ),
            (
                "edge_rust_r9",
                edge_rust_r9.clone(),
                edge_rust_r9.join("default.yml"),
            ),
            (
                "edge_rust_item_macro",
                edge_rust_item_macro.clone(),
                edge_rust_item_macro.join("default.yml"),
            ),
            (
                "edge_csharp_namespace_alias",
                edge_csharp_namespace_alias.clone(),
                edge_csharp_namespace_alias.join("default.yml"),
            ),
            (
                "edge_swift_r9",
                edge_swift_r9.clone(),
                edge_swift_r9.join("default.yml"),
            ),
            (
                "edge_csharp_r30063",
                edge_csharp_r30063.clone(),
                edge_csharp_r30063.join("default.yml"),
            ),
            (
                "edge_rust_r30063",
                edge_rust_r30063.clone(),
                edge_rust_r30063.join("default.yml"),
            ),
            (
                "edge_swift_r30063",
                edge_swift_r30063.clone(),
                edge_swift_r30063.join("default.yml"),
            ),
            (
                "edge_rust_r30063_roots",
                edge_rust_r30063_roots.clone(),
                edge_rust_r30063_roots.join("default.yml"),
            ),
            (
                "edge_swift_binding_order",
                edge_swift_binding_order.clone(),
                edge_swift_binding_order.join("default.yml"),
            ),
            (
                "edge_rust_shared_target_mods",
                edge_rust_shared_target_mods.clone(),
                edge_rust_shared_target_mods.join("default.yml"),
            ),
            (
                "edge_rust_cfg_name_value",
                edge_rust_cfg_name_value.clone(),
                edge_rust_cfg_name_value.join("default.yml"),
            ),
            (
                "edge_rust_pub_in_super",
                edge_rust_pub_in_super.clone(),
                edge_rust_pub_in_super.join("default.yml"),
            ),
            (
                "edge_csharp_compile_remove",
                edge_csharp_compile_remove.clone(),
                edge_csharp_compile_remove.join("default.yml"),
            ),
            (
                "edge_rust_file_level_test_uses",
                edge_rust_file_level_test_uses.clone(),
                edge_rust_file_level_test_uses.join("default.yml"),
            ),
            (
                "edge_rust_glob_shadowing",
                edge_rust_glob_shadowing.clone(),
                edge_rust_glob_shadowing.join("default.yml"),
            ),
            (
                "edge_rust_glob_barrel_and_namespaces",
                edge_rust_glob_barrel_and_namespaces.clone(),
                edge_rust_glob_barrel_and_namespaces.join("default.yml"),
            ),
            (
                "edge_rust_glob_diamond_chain",
                edge_rust_glob_diamond_chain.clone(),
                edge_rust_glob_diamond_chain.join("default.yml"),
            ),
            (
                "edge_rust_glob_consts_and_patterns",
                edge_rust_glob_consts_and_patterns.clone(),
                edge_rust_glob_consts_and_patterns.join("default.yml"),
            ),
            (
                "edge_rust_glob_cfg_and_fn_mod",
                edge_rust_glob_cfg_and_fn_mod.clone(),
                edge_rust_glob_cfg_and_fn_mod.join("default.yml"),
            ),
        ],
        &[("DOTNET_CLI_UI_LANGUAGE", "en-US")],
        false,
        &[],
        &mut normalize_msbuild_location,
    );
}

// Some SDKs put the project and XML location before MSB4025. Keep the
// snapshot's trailing project spelling and compare the full diagnostic.
fn normalize_msbuild_location(document: &mut serde_json::Value) {
    for case in ["broken_report", "broken_advise"] {
        let message = &mut document[case]["report"]["incomplete"][0]["message"];
        let text = message.as_str().unwrap();
        if text.contains("./csharp-bad-xml/Bad.csproj(4,1): error MSB4025:") {
            *message = text
                .replace(
                    "./csharp-bad-xml/Bad.csproj(4,1): error MSB4025:",
                    "MSBUILD : error MSB4025:",
                )
                .replace(
                    "; using static project analysis",
                    "  ./csharp-bad-xml/Bad.csproj; using static project analysis",
                )
                .into();
        }
    }
}

#[test]
fn production_exports_native_dotnet_static_check_json_snapshot() {
    let edge_csharp_uncertain_remove = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/csharp-uncertain-remove",
        ".",
    );
    assert_saved_fixture_with_env(
        "production_exports_native_dotnet_static",
        &[(
            "edge_csharp_uncertain_remove",
            edge_csharp_uncertain_remove.clone(),
            edge_csharp_uncertain_remove.join("default.yml"),
        )],
        &[("PATH", "")],
    );
}

#[test]
fn production_exports_rust_module_reexport_check_json_snapshot() {
    let root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-module-reexport",
        ".",
    );
    assert_saved_fixture(
        "production_exports_rust_module_reexport",
        &[(
            "rust_module_reexport",
            root.clone(),
            root.join("default.yml"),
        )],
    );
}

#[test]
fn production_exports_rust_name_resolution_check_json_snapshot() {
    let root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-name-resolution",
        ".",
    );
    assert_saved_fixture(
        "production_exports_rust_name_resolution",
        &[(
            "rust_name_resolution",
            root.clone(),
            root.join("default.yml"),
        )],
    );
}

#[test]
fn production_exports_rust_generic_scope_snapshot() {
    let root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-generic-scope",
        ".",
    );
    assert_saved_fixture(
        "production_exports_rust_generic_scope",
        &[("rust", root.clone(), root.join("default.yml"))],
    );
}

#[test]
fn production_exports_rust_shadow_repros_snapshot() {
    let root = rules_path(
        "production-exports-only-used-by-tests",
        "fixture/native/edge-cases/rust-shadow-repros",
        ".",
    );
    assert_saved_fixture(
        "production_exports_rust_shadow_repros",
        &[("rust", root.clone(), root.join("default.yml"))],
    );
}
