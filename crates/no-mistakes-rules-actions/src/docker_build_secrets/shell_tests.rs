use super::options::CompiledOptions;
use super::shell_build::{check_script_with_dir, ShellScanCtx};
use super::shell_invoke::DirState;
use super::{check_workflow_yaml, compile_options, ActionScriptRef, Options};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};

fn token_options() -> CompiledOptions {
    compile_options(&Options {
        secret_names: vec!["TOKEN".to_owned()],
        ..Options::default()
    })
    .unwrap()
}

#[test]
fn shell_options_and_inline_c_payloads_resolve_scripts_and_findings() {
    let opts = token_options();
    let wf = "\
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: |
          bash -euo pipefail scripts/a.sh
          sh -o errexit scripts/b.sh
          bash --rcfile init.sh scripts/c.sh
          bash -- scripts/d.sh
          bash --norc scripts/e.sh
          bash scripts/f.sh
          source scripts/g.sh
          . -- ./scripts/h.sh
          bash -c 'docker build --build-arg TOKEN=x .'
          sh -ec 'docker build --build-arg TOKEN=x .'
          bash -euo pipefail -c 'docker build --build-arg TOKEN=x .'
          env -C app bash -c './build.sh'
          bash -c
          bash -c 'bash -c \"docker build --build-arg TOKEN=x .\"'
";
    let loader = |path: &str| match path {
        "scripts/a.sh" | "scripts/b.sh" | "scripts/c.sh" | "scripts/d.sh" | "scripts/e.sh"
        | "scripts/f.sh" | "scripts/g.sh" | "scripts/h.sh" | "app/build.sh" => {
            ActionScriptRef::Found("docker build --build-arg TOKEN=1 .\n".to_owned())
        }
        _ => ActionScriptRef::Missing,
    };
    let out = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Report,
        &opts,
        &loader,
    );
    let hit_files: Vec<_> = out
        .findings
        .iter()
        .filter(|f| f.message.contains("passes secret `TOKEN`"))
        .map(|f| f.file.as_str())
        .collect();
    for expected in [
        "scripts/a.sh",
        "scripts/b.sh",
        "scripts/c.sh",
        "scripts/d.sh",
        "scripts/e.sh",
        "scripts/f.sh",
        "scripts/g.sh",
        "scripts/h.sh",
        "app/build.sh",
    ] {
        assert!(
            hit_files.contains(&expected),
            "missing {expected}: {hit_files:?}"
        );
    }
    assert_eq!(
        hit_files
            .iter()
            .filter(|&&f| f == ".github/workflows/ci.yml")
            .count(),
        4
    );
    let mut depth_diags = AnalysisDiagnostics::default();
    let depth_ctx = ShellScanCtx {
        rel: "scripts/deep.sh",
        base_line: 1,
        fixed_target: None,
        policy: Unanalyzable::Report,
        options: &opts,
    };
    let mut invoked = Vec::new();
    check_script_with_dir(
        &depth_ctx,
        "bash -c 'echo ok'\n",
        DirState::root(),
        4,
        &mut depth_diags,
        &mut invoked,
    );
    assert!(
        depth_diags
            .findings
            .iter()
            .any(|f| f.message.contains("maximum depth")),
        "{:?}",
        depth_diags.findings
    );
}

#[test]
fn env_chdir_sudo_and_cd_track_or_flag_unknown_directories() {
    let opts = token_options();
    let wf = "\
on: push
jobs:
  dirs:
    runs-on: ubuntu-latest
    steps:
      - run: |
          env -C app ./build.sh
          env --chdir=app2 ./build.sh
          env -Capp3 ./build.sh
          env NAME=val ./root_env.sh
          sudo -C 3 ./sudo_ok.sh
          env -C \"$DIR\" ./dyn_env.sh
      - run: |
          cd scripts
          ./cd_ok.sh
          (cd sub && ./subshell_ok.sh)
          ./after_subshell.sh
          cd -P deep
          ./deep_ok.sh
          cd -- ./back
          ./back_ok.sh
      - run: |
          cd \"$DYN\"
          ./dyn_cd.sh
      - run: |
          cd
          ./bare_cd.sh
      - run: |
          cd /abs
          ./abs_cd.sh
      - run: |
          cd ~/home
          ./tilde_cd.sh
      - run: |
          cd -
          ./dash_cd.sh
      - run: |
          cd ../../../outside
          ./escape_cd.sh
      - working-directory: work
        run: |
          cd inner
          ./nested.sh
";
    let loader = |path: &str| match path {
        "app/build.sh"
        | "app2/build.sh"
        | "app3/build.sh"
        | "root_env.sh"
        | "sudo_ok.sh"
        | "scripts/cd_ok.sh"
        | "scripts/sub/subshell_ok.sh"
        | "scripts/after_subshell.sh"
        | "scripts/deep/deep_ok.sh"
        | "scripts/deep/back/back_ok.sh"
        | "work/inner/deeper/leaf.sh" => {
            ActionScriptRef::Found("docker build --build-arg TOKEN=1 .\n".to_owned())
        }
        "work/inner/nested.sh" => ActionScriptRef::Found("cd deeper\n./leaf.sh\n".to_owned()),
        _ => ActionScriptRef::Missing,
    };
    let out = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Report,
        &opts,
        &loader,
    );
    let hit_files: Vec<_> = out
        .findings
        .iter()
        .filter(|f| f.message.contains("passes secret `TOKEN`"))
        .map(|f| f.file.as_str())
        .collect();
    for expected in [
        "app/build.sh",
        "app2/build.sh",
        "app3/build.sh",
        "root_env.sh",
        "sudo_ok.sh",
        "scripts/cd_ok.sh",
        "scripts/sub/subshell_ok.sh",
        "scripts/after_subshell.sh",
        "scripts/deep/deep_ok.sh",
        "scripts/deep/back/back_ok.sh",
        "work/inner/deeper/leaf.sh",
    ] {
        assert!(
            hit_files.contains(&expected),
            "missing {expected}: {hit_files:?}"
        );
    }
    let unknown_count = out
        .findings
        .iter()
        .filter(|f| f.message.contains("cannot resolve script path"))
        .count();
    assert_eq!(unknown_count, 7, "{:?}", out.findings);
}

#[test]
fn quoted_chdir_functions_pipelines_and_control_flow_scope_cd() {
    let opts = token_options();
    let wf = "\
on: push
jobs:
  flow:
    runs-on: ubuntu-latest
    steps:
      - run: |
          env --chdir=\"app\" ./q1.sh
          env -C\"app2\" ./q2.sh
          prepare() { cd app; }
          ./root_after_fn.sh
          cd app | ./pipe_root.sh
          ./after_pipe.sh
          if true; then echo ok; fi
          ./after_nocd_if.sh
          if true; then cd app; ./in_then.sh; fi
          ./after_if.sh
      - run: |
          if true; then cd app; ./in_then2.sh; else ./in_else.sh; fi
      - run: |
          if true; then cd app; elif false; then cd app; else cd app; fi
          ./same_dir.sh
      - run: |
          case x in a) cd app; ./in_case.sh;; esac
          ./after_case.sh
      - run: |
          for x in a; do cd app; ./in_loop.sh; done
          ./after_loop.sh
      - run: |
          cd scripts && ./and_ok.sh
          ./after_and.sh
      - run: |
          cd app || ./or_fallback.sh
          ./after_or.sh
";
    let loader = |path: &str| match path {
        "app/q1.sh" | "app2/q2.sh" | "root_after_fn.sh" | "pipe_root.sh" | "after_pipe.sh"
        | "after_nocd_if.sh" | "app/in_then.sh" | "app/in_then2.sh" | "in_else.sh"
        | "app/same_dir.sh" | "app/in_case.sh" | "app/in_loop.sh" | "scripts/and_ok.sh"
        | "or_fallback.sh" => {
            ActionScriptRef::Found("docker build --build-arg TOKEN=1 .\n".to_owned())
        }
        _ => ActionScriptRef::Missing,
    };
    let out = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Report,
        &opts,
        &loader,
    );
    let hit_files: Vec<_> = out
        .findings
        .iter()
        .filter(|f| f.message.contains("passes secret `TOKEN`"))
        .map(|f| f.file.as_str())
        .collect();
    for expected in [
        "app/q1.sh",
        "app2/q2.sh",
        "root_after_fn.sh",
        "pipe_root.sh",
        "after_pipe.sh",
        "after_nocd_if.sh",
        "app/in_then.sh",
        "app/in_then2.sh",
        "in_else.sh",
        "app/same_dir.sh",
        "app/in_case.sh",
        "app/in_loop.sh",
        "scripts/and_ok.sh",
        "or_fallback.sh",
    ] {
        assert!(
            hit_files.contains(&expected),
            "missing {expected}: {hit_files:?}"
        );
    }
    let unknown_count = out
        .findings
        .iter()
        .filter(|f| f.message.contains("cannot resolve script path"))
        .count();
    assert_eq!(unknown_count, 5, "{:?}", out.findings);
}
