use super::{assert_traced, fixture, DEFAULT};

#[test]
fn jinja_loaders_are_scoped_to_their_own_template_directories() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/pages/card.html",
        &["tests/test_card.py"],
    );
    assert_traced(
        &root,
        DEFAULT,
        "tests/other/card.html",
        &["tests/test_other.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_after_module_initialization() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/late/card.html",
        &["tests/test_late.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_after_resolving_parent_components() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "pages/card.html",
        &["tests/test_resolved.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_in_imported_fixtures() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "support/pages/card.html",
        &["tests/test_shared.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_across_conditional_assignments() {
    let root = fixture("python-template-loader");
    for file in ["tests/first/card.html", "tests/second/card.html"] {
        assert_traced(&root, DEFAULT, file, &["tests/test_branch.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_class_attributes_despite_local_shadowing() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/attr/card.html",
        &["tests/test_attr.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_for_annotated_assignments() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/typed/card.html",
        &["tests/test_typed.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_list_and_tuple_inputs() {
    let root = fixture("python-template-loader");
    for file in ["tests/sequence/card.html", "tests/tuple/card.html"] {
        assert_traced(&root, DEFAULT, file, &["tests/test_sequence.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_assigned_instance_attributes() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/instance/card.html",
        &["tests/test_instance.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_before_reassigning_the_directory() {
    let root = fixture("python-template-loader");
    for file in ["tests/reassigned/card.html", "tests/annotated/card.html"] {
        assert_traced(&root, DEFAULT, file, &["tests/test_reassigned.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_across_alternative_paths() {
    let root = fixture("python-template-loader");
    for dir in [
        "success",
        "exception",
        "matched",
        "default",
        "skipped",
        "entered",
    ] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_alternatives.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_on_break_without_loop_else() {
    let root = fixture("python-template-loader");
    for dir in ["broken", "whilebreak"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_alternatives.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_at_class_and_method_execution_times() {
    let root = fixture("python-template-loader");
    for dir in ["early", "later", "attribute"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_timing.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_their_own_class_setup() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/setup/card.html",
        &["tests/test_setup.py"],
    );
    assert_traced(
        &root,
        DEFAULT,
        "tests/other/card.html",
        &["tests/test_other.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_in_ordinary_imported_helpers() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "support/rendered/card.html",
        &["tests/test_helper.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_definition_time_parameter_defaults() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/parameter/card.html",
        &["tests/test_parameter.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_across_loop_iterations() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/carried/card.html",
        &["tests/test_carried.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_eager_helper_calls() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        DEFAULT,
        "tests/eager/card.html",
        &["tests/test_eager.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_unpacked_and_inherited_paths() {
    let root = fixture("python-template-loader");
    for name in ["unpack", "inherited"] {
        let file = format!("tests/{name}/card.html");
        let test = format!("tests/test_{name}.py");
        assert_traced(&root, DEFAULT, &file, &[&test]);
    }
    assert_traced(
        &root,
        DEFAULT,
        "tests/overridden/card.html",
        &["tests/test_inherited.py"],
    );
    assert_traced(
        &root,
        DEFAULT,
        "tests/other/card.html",
        &["tests/test_other.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_inherited_setup_and_diamond_paths() {
    let root = fixture("python-template-loader");
    for dir in ["diamond", "base_setup"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_diamond.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_for_deleted_templates() {
    use crate::common::{run, stdout};
    let root = fixture("python-template-loader");
    let diff = root.join("delete-template.diff");
    let output = run(&[
        "tests",
        "plan",
        "python",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        diff.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(super::selected(&plan), ["tests/test_card.py"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jinja_loaders_are_scoped_to_loop_setup_and_helper_inputs() {
    let root = fixture("python-template-loader");
    for dir in [
        "pair",
        "before_return",
        "after_return",
        "positional",
        "variadic",
        "keyword",
    ] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_arguments.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_conditional_expressions() {
    let root = fixture("python-template-loader");
    for dir in ["yes", "no"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_arguments.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_globals_autouse_and_configured_packages() {
    let root = fixture("python-template-loader");
    for dir in ["lexical", "autouse"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_lexical.py"]);
    }
    assert_traced(
        &root,
        "split.yml",
        "src/app/templates/card.html",
        &["tests/test_lexical.py"],
    );
    assert_traced(
        &root,
        DEFAULT,
        "tests/other/card.html",
        &["tests/test_other.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_the_package_root_itself() {
    let root = fixture("python-template-loader");
    assert_traced(
        &root,
        "root.yml",
        "standalone/card.html",
        &["standalone/test_root.py"],
    );
}

#[test]
fn jinja_loaders_are_scoped_to_fixture_dependencies_and_local_alternatives() {
    let root = fixture("python-template-loader");
    for dir in [
        "classmark",
        "requested",
        "marked",
        "ordered",
        "alternate",
        "comprehension",
    ] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_fixture_order.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_import_alternatives_and_fixture_results() {
    let root = fixture("python-template-loader");
    for dir in [
        "imports",
        "returned",
        "yielded",
        "delegated",
        "indirect",
        "subset",
    ] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_provider.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_helper_results_and_generator_globals() {
    let root = fixture("python-template-loader");
    for dir in ["helper_result", "generator"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_lazy.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_class_inputs() {
    let root = fixture("python-template-loader");
    for dir in ["override/pages", "method", "inherited_a", "inherited_b"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_class_inputs.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_method_effects_and_parameter_cases() {
    let root = fixture("python-template-loader");
    for dir in ["configured", "extra", "parameters", "more_params"] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_inputs.py"]);
    }
}

#[test]
fn jinja_loaders_are_scoped_to_method_and_fixture_variants() {
    let root = fixture("python-template-loader");
    for dir in [
        "variants",
        "fixture_params",
        "wrapped",
        "provider_a",
        "provider_b",
        "ancestor_a",
        "ancestor_b",
        "named",
    ] {
        let file = format!("tests/{dir}/card.html");
        assert_traced(&root, DEFAULT, &file, &["tests/test_variants.py"]);
    }
}
