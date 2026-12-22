use super::super::extract_held_client_branch::{Arm, ConditionalAlias};
use super::super::extract_held_client_flow::Flow;
use super::super::extract_held_client_hold::Hold;
use super::super::extract_held_client_tests::{
    branch_scenarios, check_branch_coverage, BOTH_RELEASE,
};
use super::invalidate_expression_writes;
use crate::ast::parse;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_span::SourceType;
use std::path::Path;

#[test]
fn invalidate_expression_writes_clears_names_and_counts_each_write() {
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("sample.ts"),
        &allocator,
        "x = 1;",
        SourceType::ts(),
    );
    let Statement::ExpressionStatement(statement) = &parsed.program.body[0] else {
        panic!("expected an expression statement");
    };
    let mut out = Vec::new();
    let mut seen = FxHashSet::default();
    let mut flow = Flow {
        checkout_methods: &[],
        factory_end_groups: &[],
        scope_ids: (0, 1),
        bindings: Default::default(),
        owner: None,
        out: &mut out,
        back_edges: &mut FxHashMap::default(),
        seen: &mut seen,
        track_throws: false,
        replaying_finalizer: false,
        replaying_loop: false,
        object_constants: Default::default(),
        nonthrowing_releases: Default::default(),
        write_counts: FxHashMap::default(),
    };
    let mut active = vec![Hold {
        names: ["x".to_owned()].into_iter().collect(),
        hidden: Vec::new(),
        conditional: vec![
            ConditionalAlias {
                name: "b".to_owned(),
                key: "x".to_owned(),
                arm: Arm::Positive,
            },
            ConditionalAlias {
                name: "x".to_owned(),
                key: "y".to_owned(),
                arm: Arm::Positive,
            },
        ],
        connect_call_start: 1,
        connect_call_end: 2,
        start: 3,
        end: 4,
        factory_end_methods: None,
        scoped_id: None,
    }];
    invalidate_expression_writes(&mut flow.write_counts, &mut active, &statement.expression);
    // names are cleared only by the binding path; conditional aliases keyed
    // or named by the written identifier are invalidated here.
    assert!(active[0].conditional.is_empty());
    assert_eq!(flow.write_counts.get("x"), Some(&1));
    invalidate_expression_writes(&mut flow.write_counts, &mut active, &statement.expression);
    assert_eq!(flow.write_counts.get("x"), Some(&2));
}

// invalidate_expression_writes lives in extract_held_client_binding: every
// write shape it scans must break the branch correlation these scenarios use.
#[test]
fn writes_to_the_condition_invalidate_the_correlation() {
    let source = branch_scenarios(&[
        (
            "reassigned",
            &format!("x = !x;\n  {BOTH_RELEASE}await pool.query(\"REASSIGNED\");"),
        ),
        (
            "updated",
            &format!("x++;\n  {BOTH_RELEASE}await pool.query(\"UPDATED\");"),
        ),
        (
            "nested",
            &format!("const y = (x = !x);\n  {BOTH_RELEASE}await pool.query(\"NESTED\");"),
        ),
    ]) + r#"
async function writtenInArm(pool, x) {
  const client = await pool.connect();
  let a = client;
  let b = client;
  if (x) {
    x = !x;
    a = null;
  } else {
    b = null;
  }
  if (x) {
    b.release();
  } else {
    a.release();
  }
  await pool.query("WRITTEN");
}
"#;
    check_branch_coverage(
        &source,
        &[
            (
                "REASSIGNED",
                true,
                "a write to the condition invalidates the correlation",
            ),
            (
                "UPDATED",
                true,
                "an update expression on the condition breaks the correlation",
            ),
            (
                "NESTED",
                true,
                "a nested assignment to the condition breaks the correlation",
            ),
            (
                "WRITTEN",
                true,
                "a write to the condition inside an arm breaks the correlation",
            ),
        ],
    );
}

#[test]
fn declaration_operands_distinguish_the_receiver_and_assignment_result() {
    use super::super::extract_held_client_tests::{covers_query, extract_held_client};
    let source = include_str!(
        "../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/ordered-initializers/src/sequence.ts"
    );
    let facts = extract_held_client(source);
    assert!(covers_query(&facts, source, "unrelated release"));
    assert!(covers_query(&facts, source, "replacement released"));
    assert!(!covers_query(&facts, source, "released through result"));
}
