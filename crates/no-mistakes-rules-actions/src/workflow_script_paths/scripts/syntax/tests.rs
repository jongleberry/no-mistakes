use super::scan_run;
use crate::workflow_script_paths::scripts::{
    scan_script_in_shell, ScriptHit, ScriptHitKind, WorkingDir,
};

fn scan_script(script: &str, initial_dir: WorkingDir, script_dirs: &[String]) -> Vec<ScriptHit> {
    scan_script_in_shell(script, initial_dir, script_dirs, None, true)
}

fn dirs() -> Vec<String> {
    vec!["scripts".to_string()]
}

fn invocation(path: &str) -> impl Fn(&ScriptHit) -> bool + '_ {
    move |hit| {
        matches!(
            &hit.kind,
            ScriptHitKind::Invocation { path: got, .. } if got == path
        )
    }
}

#[test]
fn piped_if_preserves_enclosing_depth_across_function_headers_and_subshells() {
    for body in [
        "f () { if true; then :; fi; }",
        "f(){ if true; then :; fi; }",
        "function f { if true; then :; fi; }",
        "function f() { if true; then :; fi; }",
        "function f () { if true; then :; fi; }",
        "function f(){ if true; then :; fi; }",
        "f() ( if true; then :; fi )",
    ] {
        let script = format!(": | if true; then\n  {body}\n  cd ..\nfi\n./scripts/build.sh\n");
        let hits = scan_script(&script, WorkingDir::Known(String::new()), &dirs());
        assert!(
            hits.iter().any(invocation("scripts/build.sh")),
            "{body}: {hits:?}"
        );
    }
    let ordinary = scan_script(
        ": | if true; then\n  echo \"()\" if\n  cd scripts\nfi\n./scripts/after.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        ordinary.iter().any(invocation("scripts/after.sh")),
        "{ordinary:?}"
    );
}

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
fn ruby_octal_clusters_and_bash_option_boundaries_cover_edges() {
    let hits = scan_script(
        "ruby -w00I lib scripts/build.rb\nruby -1I scripts/raw.rb\nruby --I scripts/dash.rb\nbash --init-file /dev/null -O lastpipe -c ': | cd scripts; ./init.sh'\nbash - scripts/ignored.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(hits.iter().any(invocation("scripts/build.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/raw.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/dash.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/init.sh")), "{hits:?}");
    let unclosed = scan_run(
        "bash scripts/unclosed.sh\n",
        Some("bash \"-e {0}"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        unclosed.iter().any(invocation("scripts/unclosed.sh")),
        "{unclosed:?}"
    );
    let win_nested = scan_run(
        ": | cd scripts\n./win.sh\n",
        Some(r#"C:\msys64\usr\bin\bash --rcfile "a'b" -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        win_nested.iter().any(invocation("scripts/win.sh")),
        "{win_nested:?}"
    );
    let empty_rcfile = scan_run(
        ": | cd scripts\n./empty-rc.sh\n",
        Some("bash --rcfile \"\" -O lastpipe {0}"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        empty_rcfile.iter().any(invocation("scripts/empty-rc.sh")),
        "{empty_rcfile:?}"
    );
}

#[test]
fn shell_tokens_follow_process_start_info_escaped_quotes() {
    let escaped_quote = scan_run(
        ": | cd scripts\n./esc.sh\n",
        Some(r#"bash --rcfile a\"b -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        escaped_quote.iter().any(invocation("scripts/esc.sh")),
        "{escaped_quote:?}"
    );
    let trailing_slash = scan_run(
        ": | cd scripts\n./slash.sh\n",
        Some(r#"bash --rcfile "a\\" -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        trailing_slash.iter().any(invocation("scripts/slash.sh")),
        "{trailing_slash:?}"
    );
}

#[test]
fn plain_subshells_restore_working_dir_and_keep_outer_if_depth() {
    let after_cd = scan_script(
        "(cd scripts && echo hi)\nbash scripts/present.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        after_cd.iter().any(invocation("scripts/present.sh")),
        "{after_cd:?}"
    );

    let inside_and_after = scan_script(
        "(cd scripts && bash present.sh)\nbash scripts/present.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    let paths: Vec<_> = inside_and_after
        .iter()
        .filter_map(|hit| match &hit.kind {
            ScriptHitKind::Invocation { path, .. } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(paths, ["scripts/present.sh", "scripts/present.sh"]);

    let if_subshell = scan_script(
        "if (cd scripts && false); then cd other; fi\nbash scripts/present.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        if_subshell
            .iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{if_subshell:?}"
    );

    for subshell in [
        "(cd scripts && ./build.sh ${{ matrix.app }})\n./scripts/present.sh\n",
        "(cd scripts && ./build.sh \"${{ matrix.app }}\")\n./scripts/present.sh\n",
        "(cd scripts && ./build.sh $APP)\n./scripts/present.sh\n",
    ] {
        let hits = scan_script(subshell, WorkingDir::Known(String::new()), &dirs());
        let paths: Vec<_> = hits
            .iter()
            .filter_map(|hit| match &hit.kind {
                ScriptHitKind::Invocation { path, .. } => Some(path.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            paths,
            ["scripts/build.sh", "scripts/present.sh"],
            "{subshell}"
        );
    }
}
