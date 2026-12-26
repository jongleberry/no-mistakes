use super::super::options::CompiledOptions;
use super::super::{check_workflow_yaml, compile_options, ActionScriptRef, Options};
use super::ShellWalker;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn token_options() -> CompiledOptions {
    compile_options(&Options {
        secret_names: vec!["TOKEN".to_owned()],
        ..Options::default()
    })
    .unwrap()
}

#[test]
fn quoted_chdir_functions_pipelines_and_control_flow_scope_cd() {
    let _ = std::any::type_name::<ShellWalker<'_, '_, '_>>();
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
          helper() { echo ok; }
          helper
          ./after_nocd_fn.sh
          cd app | ./pipe_root.sh
          ./after_pipe.sh
          if true; then echo ok; fi
          ./after_nocd_if.sh
          if true; then cd app; ./in_then.sh; fi
          ./after_if.sh
      - run: |
          prepare() { cd app; }
          prepare
          ./after_called_fn.sh
      - run: |
          shopt -s lastpipe
          printf '%s\\n' app | cd app
          ./after_lastpipe.sh
      - run: |
          if true; then cd app; ./in_then2.sh; else ./in_else.sh; fi
      - run: |
          if true; then cd app; elif false; then cd app; else cd app; fi
          ./same_dir.sh
      - run: |
          case x in a) cd app; ./in_case.sh;; esac
          ./after_case.sh
      - run: |
          case \"$T\" in web) cd app ;& *) ./case_fallthrough.sh ;; esac
      - run: |
          case \"$T\" in web) echo ok ;& *) ./case_fallthrough_nocd.sh ;; esac
      - run: |
          for x in a; do cd app; ./in_loop.sh; done
          ./after_loop.sh
      - run: |
          cd scripts && ./and_ok.sh
          ./after_and.sh
      - run: |
          cd scripts && # comment
          ./and_comment.sh
      - run: |
          cd app || ./or_fallback.sh
          ./after_or.sh
";
    let loader = |path: &str| match path {
        "app/q1.sh"
        | "app2/q2.sh"
        | "root_after_fn.sh"
        | "after_nocd_fn.sh"
        | "pipe_root.sh"
        | "after_pipe.sh"
        | "after_nocd_if.sh"
        | "app/in_then.sh"
        | "app/in_then2.sh"
        | "in_else.sh"
        | "app/same_dir.sh"
        | "app/in_case.sh"
        | "case_fallthrough_nocd.sh"
        | "app/in_loop.sh"
        | "scripts/and_ok.sh"
        | "scripts/and_comment.sh"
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
        "after_nocd_fn.sh",
        "pipe_root.sh",
        "after_pipe.sh",
        "after_nocd_if.sh",
        "app/in_then.sh",
        "app/in_then2.sh",
        "in_else.sh",
        "app/same_dir.sh",
        "app/in_case.sh",
        "case_fallthrough_nocd.sh",
        "app/in_loop.sh",
        "scripts/and_ok.sh",
        "scripts/and_comment.sh",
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
    assert_eq!(unknown_count, 8, "{:?}", out.findings);
}

#[test]
fn explicit_docker_subshell_function_and_case_comment_fallthrough() {
    let opts = token_options();
    let wf = "\
on: push
jobs:
  edge:
    runs-on: ubuntu-latest
    steps:
      - run: |
          docker() { cd app; }
          command docker build --build-arg TOKEN=x .
      - run: |
          (docker() { cd app; })
          docker build --build-arg TOKEN=x .
      - run: |
          case \"$T\" in
            web) cd app ;&
            # comment between arms
            *) ./after_comment_fallthrough.sh ;;
          esac
";
    let loader = |_: &str| ActionScriptRef::Missing;
    let out = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Report,
        &opts,
        &loader,
    );
    let secret_hits = out
        .findings
        .iter()
        .filter(|f| f.message.contains("passes secret `TOKEN`"))
        .count();
    assert_eq!(secret_hits, 2, "{:?}", out.findings);
    let unknown_hits = out
        .findings
        .iter()
        .filter(|f| f.message.contains("cannot resolve script path"))
        .count();
    assert_eq!(unknown_hits, 1, "{:?}", out.findings);
}

#[test]
fn computed_prefix_and_wrapper_secret_values_are_reported_while_test_values_pass() {
    let opts = compile_options(&Options {
        secret_names: vec!["NPM_TOKEN".to_owned()],
        ..Options::default()
    })
    .unwrap();
    let loader = |_: &str| ActionScriptRef::Missing;
    for (script, expected) in [
        (
            "NPM_TOKEN=$(cat token.txt) docker build --build-arg NPM_TOKEN .",
            1,
        ),
        (
            "env NPM_TOKEN=$(cat token.txt) docker build --build-arg NPM_TOKEN .",
            1,
        ),
        ("NPM_TOKEN=test docker build --build-arg NPM_TOKEN .", 0),
        ("env NPM_TOKEN=test docker build --build-arg NPM_TOKEN .", 0),
        (
            "env -u \"$DROP\" docker build --build-arg NPM_TOKEN=$SECRET .",
            1,
        ),
    ] {
        let wf = format!("on: push\njobs:\n  b:\n    steps:\n      - run: |\n          {script}\n");
        let out = check_workflow_yaml(
            ".github/workflows/ci.yml",
            &wf,
            false,
            Unanalyzable::Report,
            &opts,
            &loader,
        );
        let secret_hits = out
            .findings
            .iter()
            .filter(|f| f.message.contains("NPM_TOKEN"))
            .count();
        assert_eq!(secret_hits, expected, "{script}: {:?}", out.findings);
    }
}

#[test]
fn dynamic_env_unset_routes_bare_secret_build_arg_through_unanalyzable() {
    let opts = compile_options(&Options {
        secret_names: vec!["NPM_TOKEN".to_owned()],
        ..Options::default()
    })
    .unwrap();
    let loader = |_: &str| ActionScriptRef::Missing;
    let wf = "on: push\njobs:\n  b:\n    steps:\n      - run: |\n          env -u \"$DROP\" docker build --build-arg NPM_TOKEN .\n";
    let report = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Report,
        &opts,
        &loader,
    );
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(report.findings[0].target.as_deref(), Some("b"));
    assert!(
        report.findings[0]
            .message
            .contains("dynamic `env` option that may unset it"),
        "{}",
        report.findings[0].message
    );
    assert!(report.advisories.is_empty());

    let advise = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Advise,
        &opts,
        &loader,
    );
    assert!(advise.findings.is_empty(), "{:?}", advise.findings);
    assert_eq!(advise.advisories.len(), 1, "{:?}", advise.advisories);
    assert_eq!(advise.advisories[0].target.as_deref(), Some("b"));
    assert!(
        advise.advisories[0]
            .message
            .contains("dynamic `env` option that may unset it"),
        "{}",
        advise.advisories[0].message
    );

    let ignore = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Ignore,
        &opts,
        &loader,
    );
    assert!(ignore.findings.is_empty(), "{:?}", ignore.findings);
    assert!(ignore.advisories.is_empty(), "{:?}", ignore.advisories);

    for clean in [
        "env -u \"$DROP\" docker build --build-arg PUBLIC_URL .",
        "env -i -u \"$DROP\" docker build --build-arg NPM_TOKEN .",
        "env -u \"$DROP\" -u NPM_TOKEN docker build --build-arg NPM_TOKEN .",
    ] {
        let wf = format!("on: push\njobs:\n  b:\n    steps:\n      - run: |\n          {clean}\n");
        let out = check_workflow_yaml(
            ".github/workflows/ci.yml",
            &wf,
            false,
            Unanalyzable::Report,
            &opts,
            &loader,
        );
        assert!(out.findings.is_empty(), "{clean}: {:?}", out.findings);
        assert!(out.advisories.is_empty(), "{clean}: {:?}", out.advisories);
    }

    let leak_wf = "on: push\njobs:\n  b:\n    steps:\n      - run: |\n          env -u \"$DROP\" NPM_TOKEN=\"$SECRET\" docker build --build-arg NPM_TOKEN .\n";
    let leak = check_workflow_yaml(
        ".github/workflows/ci.yml",
        leak_wf,
        false,
        Unanalyzable::Report,
        &opts,
        &loader,
    );
    assert_eq!(leak.findings.len(), 1, "{:?}", leak.findings);
    assert!(
        leak.findings[0]
            .message
            .contains("passes secret `NPM_TOKEN`"),
        "{}",
        leak.findings[0].message
    );
}
