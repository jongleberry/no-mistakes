use super::{
    resolve_rel_path, scan_run, scan_script_in_shell, ScriptHit, ScriptHitKind, WorkingDir,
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
fn scans_direct_interpreter_runner_cd_and_nested_scripts() {
    let dirs = vec!["scripts".to_string(), "tools/ci".to_string()];
    let script = r#"
./scripts/build.sh
bash -euo pipefail scripts/lint.sh
node --experimental-strip-types scripts/check.mts --strict
pnpm exec tsx tools/ci/verify.ts
bash -c 'python3 scripts/nested.py'
echo "$(sh scripts/sub.sh)"
cd scripts && ./after-cd.sh
echo scripts/not-executed.sh
node -e 'console.log("scripts/inline.sh")'
"#;
    let hits = scan_script(script, WorkingDir::Known(String::new()), &dirs);
    let paths: Vec<_> = hits
        .iter()
        .filter_map(|hit| match &hit.kind {
            ScriptHitKind::Invocation { path, .. } => Some(path.as_str()),
            ScriptHitKind::Unanalyzable { .. } => None,
        })
        .collect();
    assert_eq!(
        paths,
        vec![
            "scripts/build.sh",
            "scripts/lint.sh",
            "scripts/check.mts",
            "tools/ci/verify.ts",
            "scripts/nested.py",
            "scripts/sub.sh",
            "scripts/after-cd.sh",
        ]
    );
    assert!(hits
        .iter()
        .all(|hit| matches!(hit.kind, ScriptHitKind::Invocation { .. })));
}

#[test]
fn reports_dynamic_and_unterminated_scripts_as_unanalyzable() {
    let dirs = dirs();
    for script in [
        r#""$RUNNER" arg"#,
        r#"eval "scripts/run.sh""#,
        r#"bash -c "$DYNAMIC_SCRIPT""#,
        r#"node "scripts/${TARGET}.mjs""#,
        r#"bash 'unterminated"#,
    ] {
        let hits = scan_script(script, WorkingDir::Known(String::new()), &dirs);
        assert!(
            hits.iter()
                .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
            "expected unanalyzable for `{script}`, got {hits:?}"
        );
    }
}

#[test]
fn scans_subcommand_package_and_interpreter_runners() {
    let dirs = dirs();
    let script = r#"
bun run --cwd . scripts/a.ts
bun x scripts/b.ts
bun --config bunfig.toml scripts/c.ts
bun -- scripts/d.ts
bun -e 'console.log("scripts/ignored.ts")'
bun --cwd .
deno run --allow-read scripts/e.ts
pwsh -File scripts/f.ps1
pwsh -WorkingDirectory . scripts/g.ps1
source scripts/h.sh
. scripts/i.sh
ruby -I lib scripts/j.rb
perl -I lib scripts/k.pl
npx -- scripts/l.mjs
uv run scripts/m.py
pnpm -C . exec node scripts/n.mjs
sh -ec 'bash scripts/o.sh'
"#;
    let hits = scan_script(script, WorkingDir::Known(String::new()), &dirs);
    let paths: Vec<_> = hits
        .iter()
        .filter_map(|hit| match &hit.kind {
            ScriptHitKind::Invocation { path, .. } => Some(path.as_str()),
            ScriptHitKind::Unanalyzable { .. } => None,
        })
        .collect();
    assert_eq!(
        paths,
        vec![
            "scripts/a.ts",
            "scripts/b.ts",
            "scripts/c.ts",
            "scripts/d.ts",
            "scripts/e.ts",
            "scripts/f.ps1",
            "scripts/g.ps1",
            "scripts/h.sh",
            "scripts/i.sh",
            "scripts/j.rb",
            "scripts/k.pl",
            "scripts/l.mjs",
            "scripts/m.py",
            "scripts/n.mjs",
            "scripts/o.sh",
        ]
    );
}

#[test]
fn scans_cd_and_dynamic_working_directory_paths() {
    let dirs = vec!["scripts".to_string(), "tools/ci".to_string()];
    let dynamic_hits = scan_script(
        "FOO=bar\nbash \"\"\nbash ./run.sh\nbash /abs/run.sh\nnode /abs/$X.js\nnode \"$SCRIPT\"\nnode \"tools/${TARGET}\"\ncd sub\n",
        WorkingDir::Dynamic("${{ inputs.dir }}".to_string()),
        &dirs,
    );
    assert!(
        dynamic_hits
            .iter()
            .filter(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. }))
            .count()
            >= 3,
        "expected dynamic dir/script unanalyzable hits, got {dynamic_hits:?}"
    );
    let known_empty_prefix = scan_script(
        "node \"$SCRIPT\"\ncat <<EOF\nunterminated",
        WorkingDir::Known(String::new()),
        &dirs,
    );
    assert_eq!(known_empty_prefix.len(), 1);
    assert_eq!(known_empty_prefix[0].token(), None);
    let known_dyn_token = scan_script("node \"$SCRIPT\"", WorkingDir::Known(String::new()), &dirs);
    assert_eq!(known_dyn_token[0].token(), Some("$SCRIPT"));
    let outside_hits = scan_script(
        "cd\n./run.sh\nnode \"$X\"\ncd sub\n",
        WorkingDir::Known("scripts".to_string()),
        &dirs,
    );
    assert!(outside_hits.is_empty(), "{outside_hits:?}");

    let cd_hits = scan_script(
        "cd \"$DIR\"\n./in-dyn.sh\ncd /tmp\n./in-tmp.sh\ncd -\n./in-prev.sh\n",
        WorkingDir::Known(String::new()),
        &dirs,
    );
    assert_eq!(cd_hits.len(), 2, "{cd_hits:?}");
    assert!(cd_hits
        .iter()
        .any(|hit| hit.token() == Some("./in-prev.sh")));

    let nested_prefix = scan_script(
        "node \"tools/${X}\"\nnode \"/abs/${X}\"\nbash -- scripts/dash.sh\nsh -o errexit -c 'bash scripts/opt.sh'\nsh --command 'bash scripts/cmd.sh'\nsh -ce 'ignored'\nbash -x\n",
        WorkingDir::Known(String::new()),
        &dirs,
    );
    assert!(nested_prefix.iter().any(|h| matches!(
        &h.kind,
        ScriptHitKind::Unanalyzable { token, .. } if token == "tools/${X}"
    )));
    let in_scripts = scan_script(
        "node \"${TARGET}.mjs\"",
        WorkingDir::Known("scripts".to_string()),
        &dirs,
    );
    assert_eq!(in_scripts.len(), 1, "{in_scripts:?}");
    assert_eq!(resolve_rel_path("", "https://example.com/a.sh"), None);
}

#[test]
fn dash_c_and_filename_globs_do_not_pass_silently() {
    let dash = scan_script(
        "dash -c 'bash scripts/check.sh'\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(dash.iter().any(invocation("scripts/check.sh")), "{dash:?}");
    let glob = scan_script(
        "bash scripts/*.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        glob.iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{glob:?}"
    );
    assert!(!glob.iter().any(invocation("scripts/*.sh")), "{glob:?}");
}

#[test]
fn conditional_cd_does_not_rewrite_later_scripts() {
    let hits = scan_script(
        "if false; then\n  cd scripts\nfi\nbash ./scripts/check.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        hits.iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{hits:?}"
    );
    assert!(
        !hits.iter().any(invocation("scripts/scripts/check.sh")),
        "{hits:?}"
    );
    let straight = scan_script(
        "cd scripts && bash ./check.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        straight.iter().any(invocation("scripts/check.sh")),
        "{straight:?}"
    );
}

#[test]
fn python_shell_is_unanalyzable() {
    let hits = scan_run(
        "runpy.run_path('scripts/check.py')\n",
        Some("python"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        matches!(
            hits.first().map(|hit| &hit.kind),
            Some(ScriptHitKind::Unanalyzable { .. })
        ),
        "{hits:?}"
    );
    let bash = scan_run(
        "bash scripts/check.sh\n",
        Some("bash"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(bash.iter().any(invocation("scripts/check.sh")), "{bash:?}");
}

#[test]
fn clustered_shell_c_scans_the_next_word() {
    let hits = scan_script(
        "sh -ce 'bash scripts/nested.sh'\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(hits.iter().any(invocation("scripts/nested.sh")), "{hits:?}");
}

#[test]
fn same_line_cd_applies_only_before_a_substitution() {
    let later = scan_script(
        "cd scripts; echo \"$(./check.sh)\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        later.iter().any(invocation("scripts/check.sh")),
        "{later:?}"
    );
    let earlier = scan_script(
        "echo \"$(./check.sh)\"; cd scripts\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(earlier.is_empty(), "{earlier:?}");
}

#[test]
fn cd_options_do_not_become_directories() {
    let physical = scan_script(
        "cd -P scripts\n./check.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        physical.iter().any(invocation("scripts/check.sh")),
        "{physical:?}"
    );
    let unknown = scan_script(
        "cd -x scripts\n./check.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        unknown
            .iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{unknown:?}"
    );
    assert!(
        unknown
            .iter()
            .all(|hit| !invocation("scripts/check.sh")(hit)),
        "{unknown:?}"
    );
}

#[test]
fn absolute_interpreter_keeps_the_script_argument() {
    let hits = scan_script(
        "/usr/bin/python3 scripts/check.py\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(hits.iter().any(invocation("scripts/check.py")), "{hits:?}");
    let inline = scan_script(
        "/usr/bin/python3 -c 'print(1)'\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(inline.is_empty(), "{inline:?}");
}

#[test]
fn package_runner_directory_flag_is_unanalyzable() {
    let hits = scan_script(
        "pnpm --dir scripts exec node check.mjs\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        hits.iter().any(|hit| {
            matches!(&hit.kind, ScriptHitKind::Unanalyzable { token, .. } if token == "--dir")
        }),
        "{hits:?}"
    );
    assert!(
        hits.iter().all(|hit| !invocation("check.mjs")(hit)),
        "{hits:?}"
    );
}

#[test]
fn mid_segment_expansion_can_still_name_a_script_dir() {
    let hits = scan_script(
        "node \"scr${PART}ipts/check.sh\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        hits.iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{hits:?}"
    );
    let prefixed = scan_script(
        "node \"other/${FILE}.sh\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        prefixed
            .iter()
            .any(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
        "{prefixed:?}"
    );
}

#[test]
fn shell_nesting_past_four_levels_is_unanalyzable() {
    let shallow = scan_script(
        "echo \"$(echo \"$(echo \"$(./scripts/check.sh)\" )\" )\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        shallow.iter().any(invocation("scripts/check.sh")),
        "{shallow:?}"
    );
    let deep = scan_script(
        "echo \"$(echo \"$(echo \"$(echo \"$(echo \"$(./scripts/check.sh)\" )\" )\" )\" )\"\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        deep.iter().any(|hit| {
            matches!(&hit.kind, ScriptHitKind::Unanalyzable { detail, .. } if detail.contains("4 levels"))
        }),
        "{deep:?}"
    );
    assert!(
        deep.iter().all(|hit| !invocation("scripts/check.sh")(hit)),
        "{deep:?}"
    );
}

#[test]
fn process_substitutions_and_subshells_keep_their_directory_scope() {
    let script = include_str!("../../../fixtures/bash-tree-adapter/script-paths.sh");
    for shell in ["bash", "sh"] {
        let hits = scan_run(
            script,
            Some(shell),
            WorkingDir::Known(String::new()),
            &dirs(),
        );
        for name in [
            "input",
            "output",
            "inside",
            "outside",
            "after-redirect",
            "after-input",
            "after-piped-definition",
            "after-definition",
            "after-heredoc",
            "after-arithmetic",
            "inside-braces",
            "check\"name",
        ] {
            assert!(
                hits.iter().any(invocation(&format!("scripts/{name}.sh"))),
                "{shell}: {hits:?}"
            );
        }
        assert_eq!(hits.len(), 14, "{shell}: {hits:?}");
        assert!(
            hits[12..]
                .iter()
                .all(|hit| matches!(hit.kind, ScriptHitKind::Unanalyzable { .. })),
            "{hits:?}"
        );
    }
}

#[test]
fn called_function_can_change_the_callers_directory() {
    for script in
        include_str!("../../../fixtures/bash-tree-adapter/called-directory.sh").split("# case")
    {
        for shell in ["bash", "sh"] {
            let root = WorkingDir::Known(String::new());
            for hits in [
                scan_run(script, Some(shell), root.clone(), &dirs()),
                super::scan_run_all(script, Some(shell), root, true),
            ] {
                assert!(hits.iter().any(invocation("scripts/before.sh")), "{hits:?}");
                assert!(
                    matches!(
                        hits.last().unwrap().kind,
                        ScriptHitKind::Unanalyzable { .. }
                    ),
                    "{hits:?}"
                );
            }
        }
    }
}
