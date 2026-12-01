use super::{ctx, sinks};
use crate::codebase::rules::query_reached_per_item::languages::resolve::project;
use crate::config::v2::Unanalyzable;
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

// Known wrong, locked as current behaviour: flip this assertion when #5083 fixes it.
// The shadow set is per function and ignores order, so a later `let` also
// downgrades the earlier proven call to an advisory.
#[test]
fn a_later_let_currently_downgrades_the_earlier_call_to_an_advisory() {
    let (proven, unproven) = lines("rust/later_let.rs", "rs");
    assert_eq!(proven, Vec::<usize>::new());
    assert_eq!(unproven, [7, 11]);
}

// Known wrong, locked as current behaviour: flip this assertion when #5083 fixes it.
// A default-argument sink is attributed to the helper at every call site,
// including a call that passes the argument explicitly.
#[test]
fn a_kotlin_default_argument_sink_is_attributed_to_an_explicit_call() {
    let (proven, _) = lines("kotlin/default_argument.kt", "kt");
    assert_eq!(proven, [7]);
}
