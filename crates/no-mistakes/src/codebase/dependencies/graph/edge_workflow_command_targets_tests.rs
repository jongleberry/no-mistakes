use super::*;

#[test]
fn workflow_run_edges_read_flag_values_of_interpreters() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase/dependencies/workflow-run-flags"),
    );
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), GraphBuildPlan::all())
        .expect("graph");
    let workflow = root.join(".github/workflows/ci.yml");
    let dependents = |file: &str| {
        let node = NodeId::file(root.join(file));
        (0..33)
            .filter(|step| {
                let from = NodeId::workflow_step(workflow.clone(), "a", *step);
                graph.edges.iter_edges().any(|(edge_from, to, kind)| {
                    edge_from == &from && *to == node && *kind == EdgeKind::WorkflowRun
                })
            })
            .collect::<Vec<usize>>()
    };
    for (file, step) in [
        ("scripts/plain.mjs", 0),
        ("scripts/hook.mjs", 1),
        ("scripts/preloaded.mjs", 1),
        ("scripts/env.mjs", 2),
        ("scripts/required.cjs", 3),
        ("scripts/equals.mjs", 3),
        ("scripts/tsx-hook.cjs", 4),
        ("scripts/tsx.ts", 4),
        ("scripts/loader.mjs", 5),
        ("scripts/ts-node.ts", 5),
        ("scripts/env-equals.mjs", 6),
        ("scripts/package.mjs", 7),
        ("scripts/shell.sh", 10),
        ("scripts/library.rb", 11),
        ("scripts/a.sh", 12),
        ("scripts/b.sh", 13),
        ("scripts/c.sh", 14),
        ("scripts/d.sh", 15),
        ("scripts/h.py", 16),
        ("scripts/f.mjs", 17),
        ("scripts/g.mjs", 18),
        ("scripts/j.mjs", 20),
        ("scripts/setup", 22),
        ("scripts/deno-env.ts", 25),
        ("scripts/deno-all-config.ts", 26),
        ("scripts/deno-config.ts", 27),
        ("scripts/deno-preload.ts", 28),
        ("scripts/deno-main.ts", 28),
    ] {
        assert_eq!(dependents(file), [step], "{file}");
    }
    assert_eq!(dependents("app/build.mjs"), [29, 30, 31]);
    for file in [
        ".env",
        "deno.json",
        "build.mjs",
        "tsx",
        "scripts/inline.mjs",
        "scripts/module.py",
        "scripts/ruby.rb",
        "scripts/i.sh",
        "scripts/k.sh",
        "scripts/l.sh",
        "scripts/m.py",
    ] {
        assert_eq!(dependents(file), [] as [usize; 0], "{file}");
    }
}
