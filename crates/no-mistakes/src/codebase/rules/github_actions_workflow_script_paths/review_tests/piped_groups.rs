use super::super::scripts::{ScriptHitKind, WorkingDir};
use super::scan_script;
use super::{dirs, invocation};

#[test]
fn piped_loops_case_and_edge_shapes_restore_working_dir() {
    for body in [
        "for x in 1; do cd scripts; done",
        "while false; do cd scripts; done",
        "until true; do cd scripts; done",
        "case a in\n  a) cd scripts ;;\nesac",
        "function",
        "-f",
        "if true; then done; fi",
        "( )",
    ] {
        let script = format!(": | {body}\n./scripts/after.sh\n");
        let hits = scan_script(&script, WorkingDir::Known(String::new()), &dirs());
        assert!(
            hits.iter().any(invocation("scripts/after.sh")),
            "{body}: {hits:?}"
        );
    }
    let nested_subshell = scan_script(
        "( if true; then cd scripts; fi ) | cat\n./scripts/after.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        nested_subshell.iter().any(invocation("scripts/after.sh")),
        "{nested_subshell:?}"
    );
    let empty_subshell = scan_script("( )", WorkingDir::Known(String::new()), &dirs());
    assert!(empty_subshell.is_empty(), "{empty_subshell:?}");
}

#[test]
fn dynamic_bash_shopt_flag_and_lastpipe_context_branches() {
    let dynamic_shopt = scan_script(
        "bash -O \"$opt\" -c ': | { cd scripts; }\n./after.sh'\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        dynamic_shopt
            .iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{dynamic_shopt:?}"
    );

    for script in [
        "shopt -s \"$opt\"\n: | { echo ok; }\n./scripts/after.sh\n",
        "shopt -s \"$opt\"\n: | { pushd scripts; cd ..; }\n./scripts/after.sh\n",
    ] {
        let hits = scan_script(script, WorkingDir::Known(String::new()), &dirs());
        assert!(
            hits.iter().any(invocation("scripts/after.sh")),
            "{script}: {hits:?}"
        );
    }

    let enabled_lastpipe = scan_script(
        "shopt -s lastpipe\n: | { cd scripts; }\n./build.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        enabled_lastpipe.iter().any(invocation("scripts/build.sh")),
        "{enabled_lastpipe:?}"
    );
}

#[test]
fn ts_node_clustered_eval_flags_stay_silent_and_option_clusters_keep_advisory() {
    for inline in [
        "ts-node --cwd=scripts -pe 'console.log(1)'\n",
        "ts-node --cwd=scripts -Te 'console.log(1)'\n",
    ] {
        let hits = scan_script(inline, WorkingDir::Known(String::new()), &dirs());
        assert!(hits.is_empty(), "{inline}: {hits:?}");
    }
    let clustered_val = scan_script(
        "ts-node --cwd=scripts -pP tsconfig.json ./build.ts\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        clustered_val.iter().any(|hit| {
            matches!(&hit.kind, ScriptHitKind::Unanalyzable { token, .. } if token == "--cwd=scripts")
        }),
        "{clustered_val:?}"
    );
}
