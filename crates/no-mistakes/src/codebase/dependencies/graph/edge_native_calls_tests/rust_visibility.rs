use super::super::{GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};
use std::path::PathBuf;

/// `(caller file, caller, callee as written, target file, target)`. The
/// fixture is a Cargo workspace that compiles, and its functions return
/// different numbers, so `cargo test` in it proves each target.
type Link = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

fn check_links(links: &[Link]) {
    let root = fixture_dir("rust-visibility");
    let plan = GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    };
    let graph = build_native_graph(&root, plan);
    for (file, caller, callee, target_file, target) in links {
        let file = rel(&root, &format!("crates/{file}"));
        let target_file = rel(&root, &format!("crates/{target_file}"));
        let sites = sites_in_caller(&graph, &file, caller);
        let site = sites
            .iter()
            .find(|site| site.source_callee.as_ref() == *callee)
            .unwrap_or_else(|| panic!("no call of {callee} in {caller}"));
        assert_eq!(
            functions(site),
            [(target_file.clone(), target.to_string())],
            "{caller} calls {callee}"
        );
        assert!(!site.has_unknown_target(), "{caller} calls {callee}");
        assert!(
            has_call_edge(&graph, &file, caller, &target_file, target),
            "{caller} calls {callee}"
        );
    }
}

fn functions(site: &ResolvedCallSite) -> Vec<(PathBuf, String)> {
    site.targets()
        .filter_map(|candidate| match candidate.target {
            KnownCallTargetRef::RepositoryFunction { file, scope } => Some((file, scope)),
            KnownCallTargetRef::ModuleExport {
                repository_target, ..
            } => repository_target,
            KnownCallTargetRef::Global { .. } => None,
        })
        .map(|(file, scope)| (file.to_path_buf(), scope.to_string()))
        .collect()
}

#[test]
fn trait_impls_of_types_from_elsewhere_keep_their_calls() {
    let file = "app/src/convert.rs";
    check_links(&[
        (file, "parses", "Config::from", file, "Config::from"),
        (file, "parses", "config.validate", file, "Config::validate"),
        (file, "tests::converts", "Config::from", file, "Config::from"),
        (file, "tests::converts", "config.validate", file, "Config::validate"),
        (file, "tests::builds_a_union", "Raw::default", file, "Raw::default"),
        (file, "tests::builds_a_generated_type", "Generated::default", file, "Generated::default"),
    ]);
}

#[test]
fn enum_and_module_globs_do_not_hide_an_outer_glob() {
    let paint = "app/src/paint.rs";
    let brush = "app/src/brush.rs";
    let palette = "app/src/palette.rs";
    check_links(&[
        (paint, "tests::imports_the_enum_by_name", "mix", paint, "mix"),
        (paint, "tests::imports_the_enum_through_a_reexport", "mix", paint, "mix"),
        (paint, "tests::imports_a_module_through_two_globs", "dark", palette, "shades::dark"),
        (paint, "tests::imports_a_module_through_two_globs", "compare", paint, "compare"),
        (brush, "tests::imports_the_enum_through_a_glob", "stroke", brush, "stroke"),
        (brush, "tests::imports_two_enums_in_one_block", "stroke", brush, "stroke"),
    ]);
}

#[test]
fn a_file_with_two_parents_keeps_its_restricted_items() {
    let shared = "app/src/shared.rs";
    let common = "app/tests/common/mod.rs";
    let helpers = "app/tests/helpers.rs";
    let models = "app/src/models.rs";
    let beside = "tests::reads_the_level_beside_a_crate_glob";
    check_links(&[
        (shared, "tests::reads_the_level", "level", shared, "level"),
        (shared, "tests::reads_the_level", "depth", shared, "depth"),
        (shared, beside, "level", shared, "level"),
        (shared, beside, "build", models, "build"),
        ("app/tests/first.rs", "starts_first", "setup", common, "setup"),
        ("app/tests/first.rs", "starts_first", "teardown", common, "teardown"),
        ("app/tests/first.rs", "starts_first", "seed", helpers, "seed"),
        ("app/tests/second.rs", "starts_second", "setup", common, "setup"),
        ("app/tests/second.rs", "starts_second", "teardown", common, "teardown"),
        ("app/tests/second.rs", "starts_second", "seed", helpers, "seed"),
    ]);
}

#[test]
fn inner_globs_answer_through_reexports_and_only_for_functions() {
    let file = "app/src/shadows.rs";
    let left = "app/src/left.rs";
    let right = "app/src/right.rs";
    check_links(&[
        (file, "reads_the_inner_prelude", "helper", left, "helper"),
        (file, "passes_the_inner_prelude", "only_right", right, "only_right"),
        (file, "calls_through_the_prelude", "crate::prelude::helper", left, "helper"),
        (file, "calls_an_inline_reexport", "crate::prelude::inline::only_right", right, "only_right"),
        (file, "passes_a_module_of_the_same_name", "only_right", right, "only_right"),
    ]);
}

#[test]
fn path_restricted_items_are_visible_in_their_path_only() {
    let file = "app/src/scoped.rs";
    let left = "app/src/left.rs";
    check_links(&[
        (file, "target::below::reads_above", "helper", file, "target::helper"),
        (file, "reads_a_scoped_item", "near", file, "target::near"),
        (file, "passes_a_scoped_item", "helper", left, "helper"),
    ]);
}

#[test]
fn path_restricted_items_resolve_below_an_included_file() {
    let file = "app/src/vault.rs";
    let door = "app/src/vault/door.rs";
    let lock = "app/src/vault/door/lock.rs";
    check_links(&[
        (file, "hall::enters", "open", door, "open"),
        (file, "hall::enters", "unlock", lock, "unlock"),
    ]);
}

#[test]
fn a_crate_import_of_its_own_name_reaches_the_module() {
    let file = "app/src/workspace_import.rs";
    let root = "engine/src/lib.rs";
    let inner = "engine/src/inner.rs";
    check_links(&[
        (file, "starts_the_module", "engine::start", inner, "engine::start"),
        (file, "starts_the_crate", "engine::start", root, "start"),
    ]);
}

#[test]
fn an_external_inner_glob_keeps_the_outer_function_as_a_candidate() {
    let root = fixture_dir("rust-visibility");
    let plan = GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    };
    let graph = build_native_graph(&root, plan);
    let paint = rel(&root, "crates/app/src/paint.rs");
    let caller = "tests::imports_an_external_enum";
    let sites = sites_in_caller(&graph, &paint, caller);
    let site = sites
        .iter()
        .find(|site| site.source_callee == std::sync::Arc::from("compare"))
        .expect("compare call site");

    // `use std::cmp::Ordering::*` can bring in any name, so no edge is proven.
    // The call still names the function that it reaches when it does not.
    assert_eq!(functions(site), [(paint.clone(), "compare".to_string())]);
    assert_eq!(site.target_nodes().count(), 1);
    assert!(site.has_unknown_target());
    assert!(!has_call_edge(&graph, &paint, caller, &paint, "compare"));
}
