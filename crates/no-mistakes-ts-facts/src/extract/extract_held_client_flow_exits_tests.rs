use super::extract_held_client_flow_exits::{Exit, Exits};
use super::extract_held_client_hold::Hold;
use super::extract_held_client_tests::{branch_scenarios, check_branch_coverage, BOTH_RELEASE};

fn hold(names: &[&str]) -> Hold {
    Hold {
        names: names.iter().map(|name| name.to_string()).collect(),
        hidden: Vec::new(),
        conditional: Vec::new(),
        connect_call_start: 1,
        connect_call_end: 2,
        start: 3,
        end: 4,
        factory_end_methods: None,
        scoped_id: None,
    }
}

#[test]
fn exits_add_take_and_append_reset_holds_to_the_exit_point() {
    let mut exits = Exits::default();
    exits.add(Exit::Break(None), &[hold(&["client"])], 10);
    let taken = exits.take(Exit::Break(None)).unwrap();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].start, 10);
    assert!(exits.take(Exit::Break(None)).is_none());
    exits.add(Exit::Throw, &[hold(&["client"])], 8);
    let mut other = Exits::default();
    other.add(Exit::Throw, &[hold(&["other"])], 9);
    exits.append(other, 12);
    let merged = exits.take(Exit::Throw).unwrap();
    assert!(!merged.is_empty());
    assert!(merged.iter().all(|hold| hold.start == 12));
}

#[test]
fn shadowed_condition_binding_breaks_the_correlation() {
    let source = branch_scenarios(&[(
        "shadowed",
        &format!(
            "{{\n    function x() {{}}\n    {BOTH_RELEASE}  }}\n  await pool.query(\"SHADOWED\");"
        ),
    )]);
    check_branch_coverage(
        &source,
        &[(
            "SHADOWED",
            true,
            "a shadowing binding breaks the correlation",
        )],
    );
}

#[test]
fn shadowed_condition_initialization_preserves_the_outer_correlation() {
    let source = branch_scenarios(&[(
        "shadowed_key_control",
        &format!(
            "{{\n    let x = false;\n  }}\n  {BOTH_RELEASE}await pool.query(\"SHADOWED_KEY_CONTROL\");"
        ),
    )]);
    check_branch_coverage(
        &source,
        &[(
            "SHADOWED_KEY_CONTROL",
            false,
            "initializing a shadowing condition binding does not write the outer condition",
        )],
    );
}
