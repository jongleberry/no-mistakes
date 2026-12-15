use super::{ctx, sinks};
use crate::query_reached_per_item::project;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use std::path::Path;

fn lines(rel: &str, extension: &str) -> (Vec<usize>, Vec<usize>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/language-shadowed-helpers");
    let source = std::fs::read_to_string(root.join(rel)).unwrap();
    let sinks = sinks();
    let findings = project(
        rel,
        Some(&source),
        extension,
        &ctx(&sinks, Unanalyzable::Advise),
    );
    let (proven, unproven): (Vec<_>, Vec<_>) = findings
        .iter()
        .partition(|finding| finding.causes.is_empty());
    (
        proven.iter().map(|finding| finding.line).collect(),
        unproven.iter().map(|finding| finding.line).collect(),
    )
}

#[test]
fn a_local_that_shadows_a_query_reaching_helper_is_not_reported() {
    for (rel, extension) in [
        ("python/assignment.py", "py"),
        ("python/lambda_param.py", "py"),
        ("python/default_argument.py", "py"),
        ("go/var_declaration.go", "go"),
        ("go/closure_local.go", "go"),
        ("rust/closure_binding.rs", "rs"),
        ("rust/tuple_struct.rs", "rs"),
    ] {
        let (proven, _) = lines(rel, extension);
        assert_eq!(proven, Vec::<usize>::new(), "{rel}");
    }
}

#[test]
fn a_later_let_only_shadows_subsequent_calls() {
    let (proven, unproven) = lines("rust/later_let.rs", "rs");
    assert_eq!(proven, [7]);
    assert_eq!(unproven, [11]);
}

// Known wrong, locked as current behaviour: flip this assertion when #5083 fixes it.
// A default-argument sink is attributed to the helper at every call site,
// including a call that passes the argument explicitly.
#[test]
fn a_kotlin_default_argument_sink_is_attributed_to_an_explicit_call() {
    let (proven, _) = lines("kotlin/default_argument.kt", "kt");
    assert_eq!(proven, [7]);
}

#[test]
fn pattern_bindings_end_at_the_branch_boundary() {
    let (proven, unproven) = lines("rust/patterns.rs", "rs");
    assert_eq!(proven, [7, 11, 16]);
    assert_eq!(unproven, [5, 10, 14]);
}

#[test]
fn clean_futures_and_known_conversions_keep_only_operand_calls_and_ambiguous_dispatch() {
    assert_eq!(lines("rust/clean_future.rs", "rs"), (vec![], vec![]));
    assert_eq!(lines("go/conversion.go", "go"), (vec![8], vec![9]));
}

#[test]
fn an_indirect_await_keeps_the_helper_and_loop_unresolved() {
    assert_eq!(
        lines("rust/stored_future.rs", "rs"),
        (vec![], vec![7, 8, 9])
    );
}
