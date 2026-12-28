//! Every function of the fixture says in its name whether it may change SQL.

use super::{expr, Reader};
use crate::embedded::helpers::program::exec::Callee;
use crate::embedded::helpers::program::tests::{load, load_facts};
use crate::embedded::helpers::program::{Expr, Stmt};

#[test]
fn only_a_body_known_in_full_that_writes_no_sql_is_silent() {
    let facts = load_facts("silent.ts");
    let is_silent = |name: &str| {
        let program = facts.exported_programs.get(name);
        program.map_or_else(
            || facts.silent_functions.contains(name),
            |program| program.is_silent(),
        )
    };
    let keeps_builders = |name: &str| {
        let program = facts.exported_programs.get(name);
        program.map_or_else(|| is_silent(name), |program| program.keeps_builders())
    };
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/embedded/programs/silent.ts"
    );
    let source = std::fs::read_to_string(path).unwrap();
    let mut checked = 0;
    for line in source.lines() {
        let Some(name) = line
            .strip_prefix("export async function ")
            .or_else(|| line.strip_prefix("export function "))
            .or_else(|| line.strip_prefix("export const "))
            .and_then(|rest| rest.split(['(', ' ']).next())
        else {
            continue;
        };
        assert_eq!(is_silent(name), name.starts_with("silent"), "{name}");
        // A copy into new SQL leaves the caller's statement alone.
        let keeps = !name.starts_with("writes") || name == "writesTag";
        assert_eq!(keeps_builders(name), keeps, "{name}");
        checked += 1;
    }
    assert_eq!(checked, 59);
}

/// The answer for a helper that could not be run says which kind it is.
#[test]
fn a_failed_helper_says_whether_it_may_have_changed_sql() {
    let facts = load_facts("silent.ts");
    let failure = |name: &str| facts.exported_programs[name].failure();
    assert!(matches!(failure("silentReads"), Callee::Silent));
    assert!(matches!(failure("writesAppend"), Callee::Unresolved));
    assert!(matches!(failure("writesThroughCall"), Callee::Unresolved));
    let positional = &load("fragments.ts")["isOpen"];
    assert!(matches!(positional.failure(), Callee::Failed));
    // A helper that only joins a list says nothing about SQL when it is unread.
    let joins = &load("columns.ts")["ordinary"];
    assert!(matches!(joins.failure(), Callee::Unresolved));
}

/// Code that was not lowered is never taken for harmless.
#[test]
fn unread_code_is_not_silent() {
    assert!(!expr(&Expr::Opaque));
    let mut reader = Reader::new(None, super::args::ArgMode::Strict);
    assert!(!reader.stmt(&Stmt::Opaque));
    assert!(expr(&Expr::Null) && reader.stmt(&Stmt::Throw));
}

#[test]
fn keeps_builders_with_respects_call_site_argument_shapes() {
    use super::CallArg::{Builder, MayHoldBuilder, NoBuilder, Object};
    let facts = load_facts("silent-context.ts");
    let prog = |name: &str| {
        facts
            .exported_programs
            .get(name)
            .unwrap_or_else(|| panic!("missing exported_programs[{name}]"))
    };

    assert!(prog("logWithContext").keeps_builders_with(&[Builder, NoBuilder]));
    assert!(!prog("logWithContext").keeps_builders_with(&[Builder, Builder]));
    assert!(!prog("logWithContext").keeps_builders_with(&[
        Builder,
        Object(vec![("requestId".into(), Builder)].into(), false)
    ]));
    assert!(!prog("logWithContext")
        .keeps_builders_with(&[Builder, Object(vec![("s".into(), Builder)].into(), true)]));
    assert!(!prog("logWithContext").keeps_builders_with(&[Builder, MayHoldBuilder]));

    assert!(prog("logUnion").keeps_builders_with(&[Builder]));
    assert!(!prog("logUnion")
        .keeps_builders_with(&[Object(vec![("text".into(), Builder)].into(), false)]));
    assert!(prog("logTextShape").keeps_builders_with(&[Builder]));
    assert!(!prog("logTextShape")
        .keeps_builders_with(&[Object(vec![("text".into(), Builder)].into(), false)]));

    let closed_entry = Object(
        vec![("statement".into(), Builder), ("context".into(), NoBuilder)].into(),
        false,
    );
    let open_entry = Object(vec![("statement".into(), Builder)].into(), true);
    let leaked_entry = Object(
        vec![
            ("statement".into(), Builder),
            (
                "context".into(),
                Object(vec![("requestId".into(), Builder)].into(), false),
            ),
        ]
        .into(),
        false,
    );
    assert!(prog("logEntryWithContext").keeps_builders_with(std::slice::from_ref(&closed_entry)));
    assert!(!prog("logEntryWithContext").keeps_builders_with(std::slice::from_ref(&open_entry)));
    assert!(prog("logEntryWhole").keeps_builders_with(&[closed_entry]));
    assert!(!prog("logEntryWhole").keeps_builders_with(&[open_entry]));
    assert!(!prog("logEntryWhole").keeps_builders_with(&[leaked_entry]));

    assert!(prog("logWholeContext").keeps_builders_with(&[Builder, NoBuilder]));
    assert!(!prog("logWholeContext").keeps_builders_with(&[
        Builder,
        Object(
            vec![("requestId".into(), NoBuilder), ("extra".into(), Builder)].into(),
            false,
        ),
    ]));
    assert!(prog("wrapDefault").keeps_builders_with(&[Builder]));
    assert!(prog("wrapObjDefault")
        .keeps_builders_with(&[Object(vec![("statement".into(), Builder)].into(), false,)]));
    for unsafe_fn in ["badDefault", "badFieldDefault", "callContextMethod"] {
        assert!(
            !facts.exported_programs.contains_key(unsafe_fn),
            "{unsafe_fn}"
        );
        assert!(!facts.silent_functions.contains(unsafe_fn), "{unsafe_fn}");
    }

    assert!(prog("logWithContextAsync").keeps_builders_with(&[Builder, NoBuilder]));
    assert!(!prog("logWithContextAsync").keeps_builders_with(&[Builder, MayHoldBuilder]));
    assert!(prog("logLocalFromContext").keeps_builders_with(&[Builder, NoBuilder]));
}
