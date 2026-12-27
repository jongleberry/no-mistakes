use crate::codebase::workflow_topology::{
    load_workflow_topology, render_mermaid::render_workflow_topology_mermaid,
};
use crate::config::v2::schema::CiConfig;

// Output cases moved to cli_gha_snapshot_workflow_topology.

#[test]
fn mermaid_keeps_one_lock_per_expression_while_the_rule_collides() {
    // Expression groups share a finding here and still draw one Mermaid lock
    // per declaration. Literal `shared` is the opposite: one diagram lock.
    let root = super::fixture("group-collisions/fail");
    let topology = load_workflow_topology(&root, &CiConfig::default(), &[]);
    let diagram = render_workflow_topology_mermaid(&topology);
    let lock_nodes = diagram
        .lines()
        .filter(|line| line.contains("{{\"lock:"))
        .count();
    assert_eq!(lock_nodes, 5, "{diagram}");
    assert_eq!(diagram.matches("lock: shared").count(), 1, "{diagram}");
    assert_eq!(
        diagram.matches("lock: ${{ github.ref }}").count(),
        2,
        "{diagram}"
    );
    assert_eq!(
        diagram
            .matches("lock: ${{ github.workflow }}-${{ github.ref }}")
            .count(),
        2,
        "{diagram}"
    );
}
