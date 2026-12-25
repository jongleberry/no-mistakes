use super::{
    check_dockerfile_document, check_dockerfile_source, check_shell_source, check_workflow_yaml,
    compile_options, unresolved, validate_options, ActionScriptRef, Options, RULE_ID,
};
use crate::dockerfile_document::DockerfileDocument;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn none_script(_: &str) -> ActionScriptRef {
    ActionScriptRef::Missing
}

#[test]
fn dockerfile_arg_and_env_checks_all_forms() {
    let opts = compile_options(&Options {
        secret_names: vec!["SENTRY_AUTH_TOKEN".to_owned(), "API_KEY".to_owned()],
        ..Options::default()
    })
    .unwrap();
    let df = "\
FROM node:22
ARG SENTRY_AUTH_TOKEN
ARG OTHER_ARG=ok
ARG API_KEY=default_val
ENV SENTRY_AUTH_TOKEN=inline
ENV FOO=1 API_KEY=2
ENV SENTRY_AUTH_TOKEN legacy_space
ONBUILD ARG SENTRY_AUTH_TOKEN
ONBUILD ENV API_KEY=3
RUN --mount=type=secret,id=SENTRY_AUTH_TOKEN env
";
    let out = check_dockerfile_source("Dockerfile", df, Unanalyzable::Report, &opts);
    assert_eq!(out.findings.len(), 7, "{:?}", out.findings);
    assert!(out.findings.iter().all(|f| f.rule == RULE_ID));
    assert!(out.findings.iter().all(
        |f| f.message.contains("--secret id=") && f.message.contains("RUN --mount=type=secret")
    ));

    let empty_names = compile_options(&Options::default()).unwrap();
    assert!(
        check_dockerfile_source("Dockerfile", df, Unanalyzable::Report, &empty_names)
            .findings
            .is_empty()
    );

    let bad_escape = check_dockerfile_source(
        "Dockerfile",
        "# escape=`\nFROM scratch\n",
        Unanalyzable::Advise,
        &opts,
    );
    assert_eq!(bad_escape.advisories.len(), 1);
    let no_tree = check_dockerfile_document(
        "Dockerfile",
        &DockerfileDocument {
            source: "FROM scratch\n".into(),
            tree: None,
            syntax_error_line: None,
            frontend: None,
            unsupported_escape_line: None,
        },
        Unanalyzable::Advise,
        &opts,
    );
    assert_eq!(no_tree.advisories.len(), 1);
    let broken = check_dockerfile_source("Dockerfile", "ENV\n", Unanalyzable::Advise, &opts);
    assert_eq!(broken.advisories.len(), 1);
}

#[test]
fn workflow_build_push_action_and_clean_secrets_block() {
    let opts = compile_options(&Options {
        secret_names: vec!["SENTRY_AUTH_TOKEN".to_owned()],
        build_push_actions: vec![
            "docker/build-push-action".to_owned(),
            "my-org/build-push".to_owned(),
        ],
        ..Options::default()
    })
    .unwrap();
    let wf = "\
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: docker/build-push-action@v6
        with:
          build-args: |
            # comment ignored
            NODE_ENV=production
            SENTRY_AUTH_TOKEN=${{ secrets.SENTRY_AUTH_TOKEN }}
            CUSTOM=${{ secrets['OTHER_SECRET'] }}
            DYN=${{ secrets[inputs.k] }}
            QUOTED=\"${{ secrets.IN_QUOTES }}\"
            ${{ secrets.WHOLE_ENTRY }}
          secrets: |
            SENTRY_AUTH_TOKEN=${{ secrets.SENTRY_AUTH_TOKEN }}
      - uses: my-org/build-push@v1
        with:
          build-args:
            - SENTRY_AUTH_TOKEN=hardcoded
            - OK=plain
      - uses: docker/build-push-action@v6
        with:
          build-args: \"${{ secrets.UNCLOSED\"
      - uses: docker/build-push-action@v6
        with:
          build-args:
            - 123
      - uses: docker/build-push-action@v6
        with:
          build-args:
            nested: true
";
    let out = check_workflow_yaml(
        ".github/workflows/ci.yml",
        wf,
        false,
        Unanalyzable::Advise,
        &opts,
        &none_script,
    );
    assert_eq!(out.findings.len(), 6, "{:?}", out.findings);
    assert!(!out.findings.iter().any(|f| f.message.contains("NODE_ENV")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.message.contains("id=WHOLE_ENTRY,env=WHOLE_ENTRY")));
    assert_eq!(out.advisories.len(), 3, "{:?}", out.advisories);
    let sentry_line = out
        .findings
        .iter()
        .find(|f| f.message.contains("SENTRY_AUTH_TOKEN") && f.file == ".github/workflows/ci.yml")
        .unwrap()
        .line;
    assert_eq!(sentry_line, 11);
}

#[test]
fn shell_docker_build_commands_composite_and_invoked_scripts() {
    let opts = compile_options(&Options {
        secret_names: vec!["API_SECRET".to_owned(), "NPM_TOKEN".to_owned()],
        ..Options::default()
    })
    .unwrap();
    let wf = "\
on: push
jobs:
  docker-job:
    runs-on: ubuntu-latest
    steps:
      - run: |
          DOCKER_BUILDKIT=1 docker build --build-arg API_SECRET=literal --secret id=NPM_TOKEN,env=NPM_TOKEN .
          env FOO=bar /usr/bin/docker -H unix:///var/run/docker.sock buildx build --build-arg=OTHER=\"${{ secrets.DYN_SECRET }}\" .
          sudo --preserve-env docker builder build --build-arg '${{ secrets.PAIR }}' -- --build-arg IGNORED=1
          docker run --env API_SECRET=ok alpine
          ./scripts/build.sh
          ./scripts/build.sh
          ./scripts/unreadable.sh
      - shell: pwsh
        run: Write-Host 'not bash syntax ['
      - working-directory: sub
        run: ./run.sh
";
    let loader = |path: &str| match path {
        "scripts/build.sh" => ActionScriptRef::Found(
            "#!/usr/bin/env bash\ndocker build --build-arg NPM_TOKEN=$NPM_TOKEN .\n".to_owned(),
        ),
        "scripts/unreadable.sh" => ActionScriptRef::Unreadable("bad utf-8".to_owned()),
        _ => ActionScriptRef::Missing,
    };
    let out = check_workflow_yaml(
        ".github/workflows/deploy.yml",
        wf,
        false,
        Unanalyzable::Advise,
        &opts,
        &loader,
    );
    assert_eq!(out.findings.len(), 4, "{:?}", out.findings);
    assert!(out
        .findings
        .iter()
        .any(|f| f.message.contains("--secret id=PAIR,env=PAIR")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.file == "scripts/build.sh" && f.message.contains("NPM_TOKEN")));
    assert_eq!(out.advisories.len(), 1, "{:?}", out.advisories);

    let comp = "\
runs:
  using: Composite
  steps:
    - run: docker build --build-arg=API_SECRET=x .
      shell: bash
";
    let comp_out = check_workflow_yaml(
        ".github/actions/web/action.yml",
        comp,
        true,
        Unanalyzable::Report,
        &opts,
        &none_script,
    );
    assert_eq!(comp_out.findings.len(), 1);
    assert_eq!(comp_out.findings[0].target.as_deref(), Some("composite"));
}

#[test]
fn shell_direct_inactive_and_option_validation_edges() {
    let opts = compile_options(&Options {
        secret_names: vec!["API_SECRET".to_owned()],
        report_secret_expressions: false,
        ..Options::default()
    })
    .unwrap();
    let out = check_shell_source(
        "scripts/deploy.sh",
        "docker build --build-arg FOO=${{ secrets.api_secret }} --build-arg BAR=${{ secrets.OTHER }} --build-arg .",
        Unanalyzable::Report,
        &opts,
    );
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);

    let unclosed = check_shell_source(
        "scripts/bad.sh",
        "echo ${{ secrets.UNCLOSED",
        Unanalyzable::Advise,
        &opts,
    );
    assert_eq!(unclosed.advisories.len(), 1);

    let bad_bash = check_shell_source(
        "scripts/syntax.sh",
        "if then fi (",
        Unanalyzable::Advise,
        &opts,
    );
    assert_eq!(bad_bash.advisories.len(), 1);

    let inactive = compile_options(&Options {
        secret_names: vec![],
        report_secret_expressions: false,
        ..Options::default()
    })
    .unwrap();
    assert!(inactive.is_inactive());
    assert!(check_shell_source(
        "a.sh",
        "docker build --build-arg X=${{ secrets.X }} .",
        Unanalyzable::Report,
        &inactive
    )
    .findings
    .is_empty());
    assert!(check_workflow_yaml(
        "a.yml",
        "jobs: [",
        true,
        Unanalyzable::Report,
        &inactive,
        &none_script
    )
    .findings
    .is_empty());

    for bad in [
        Options {
            secret_names: vec!["".to_owned()],
            ..Options::default()
        },
        Options {
            secret_names: vec!["BAD-NAME".to_owned()],
            ..Options::default()
        },
        Options {
            build_push_actions: vec!["docker/build-push-action@v6".to_owned()],
            ..Options::default()
        },
        Options {
            build_push_actions: vec!["no-slash".to_owned()],
            ..Options::default()
        },
        Options {
            dockerfile_globs: vec!["".to_owned()],
            ..Options::default()
        },
        Options {
            exclude_paths: vec!["[invalid".to_owned()],
            ..Options::default()
        },
    ] {
        assert!(validate_options(&bad).is_err(), "{bad:?}");
    }
    assert_eq!(unresolved("f", 2, "t", "d").line, 2);
}

#[test]
fn quoted_literals_yaml_shapes_and_nested_scripts() {
    let opts = compile_options(&Options {
        secret_names: vec!["API_SECRET".to_owned()],
        ..Options::default()
    })
    .unwrap();
    let quoted_ok = check_shell_source(
        "scripts/ok.sh",
        "docker build --build-arg SAFE=\"${{ 'secrets.IGNORED' || \\\"secrets.ALSO_IGNORED\\\" }}\" --build-arg=${{ secrets['API_SECRET'] }} .",
        Unanalyzable::Report,
        &opts,
    );
    assert_eq!(quoted_ok.findings.len(), 1, "{:?}", quoted_ok.findings);

    for edge in [
        "jobs: [\n",
        "- item\n",
        "on: push\n",
        "jobs:\n  reusable:\n    uses: org/repo/.github/workflows/ci.yml@v1\n  bad: 1\n",
    ] {
        let out = check_workflow_yaml(
            ".github/workflows/edge.yml",
            edge,
            false,
            Unanalyzable::Advise,
            &opts,
            &none_script,
        );
        assert!(out.findings.is_empty());
    }
    let non_comp = check_workflow_yaml(
        ".github/actions/js/action.yml",
        "runs:\n  using: node20\n  main: dist/index.js\n",
        true,
        Unanalyzable::Report,
        &opts,
        &none_script,
    );
    assert!(non_comp.findings.is_empty());

    let nested_wf = "\
on: push
defaults:
  run:
    working-directory: scripts
jobs:
  run:
    runs-on: ubuntu-latest
    steps:
      - run: ./outer.sh
      - working-directory: ${{ inputs.dir }}
        run: ./inner.sh
      - working-directory: ../outside
        run: ./inner.sh
      - run: docker buildx --builder mybuilder build --build-arg API_SECRET=1 .
  pwsh_defaults:
    runs-on: ubuntu-latest
    defaults:
      run:
        shell: pwsh
    steps:
      - run: \"Write-Host [ok]\"
  win_defaults:
    runs-on: windows-latest
    steps:
      - run: \"Write-Host [ok]\"
      - shell: bash
        run: docker build --build-arg API_SECRET=1 .
  win_seq:
    runs-on: [self-hosted, windows]
    steps:
      - run: \"Write-Host [ok]\"
";
    let nested_loader = |path: &str| match path {
        "scripts/outer.sh" => ActionScriptRef::Found("./inner.sh\n".to_owned()),
        "scripts/inner.sh" => ActionScriptRef::Found("bash ./leaf.sh\n".to_owned()),
        "scripts/leaf.sh" => {
            ActionScriptRef::Found("docker build --build-arg API_SECRET=1 .\n".to_owned())
        }
        _ => ActionScriptRef::Missing,
    };
    let nested_out = check_workflow_yaml(
        ".github/workflows/nested.yml",
        nested_wf,
        false,
        Unanalyzable::Report,
        &opts,
        &nested_loader,
    );
    assert_eq!(nested_out.findings.len(), 3, "{:?}", nested_out.findings);
    assert!(
        nested_out.advisories.is_empty(),
        "{:?}",
        nested_out.advisories
    );
    assert!(nested_out
        .findings
        .iter()
        .any(|f| f.file == "scripts/leaf.sh"));
    assert!(nested_out
        .findings
        .iter()
        .any(|f| f.file == ".github/workflows/nested.yml" && f.line == 14));
    assert!(nested_out
        .findings
        .iter()
        .any(|f| f.file == ".github/workflows/nested.yml" && f.line == 27));

    let expr_opts = compile_options(&Options {
        secret_names: vec!["API_SECRET".to_owned()],
        report_secret_expressions: false,
        ..Options::default()
    })
    .unwrap();
    let comma_and_quoted = check_shell_source(
        "scripts/exprs.sh",
        "docker build --build-arg A=\"${{ inputs['secrets'] }}\" --build-arg B=\"${{ inputs. secrets }}\" --build-arg C=\"${{ format('{0},{1}', secrets.API_SECRET, secrets.OTHER) }}\" .",
        Unanalyzable::Report,
        &expr_opts,
    );
    assert_eq!(
        comma_and_quoted.findings.len(),
        1,
        "{:?}",
        comma_and_quoted.findings
    );
    assert!(comma_and_quoted.findings[0].message.contains("API_SECRET"));
    let default_ws = check_shell_source(
        "scripts/ws.sh",
        "docker build --build-arg X=\"${{ inputs. secrets }}\" .",
        Unanalyzable::Report,
        &compile_options(&Options::default()).unwrap(),
    );
    assert!(default_ws.findings.is_empty());

    let wrapper_wf = "on: push\njobs:\n  wrap:\n    runs-on: build-windows-images\n    steps:\n      - run: env -u FOO -C /tmp -- FOO=1 docker build --build-arg=\"API_SECRET\"=\"1\" .\n      - run: sudo -u root -- docker build --build-arg 'API'_'SECRET'=1 .\n      - working-directory: dir_miss\n        run: ../wrap.sh\n      - working-directory: dir_hit\n        run: |\n          source ../wrap.sh\n          . ../wrap.sh\n";
    let wrapper_loader = |path: &str| match path {
        "wrap.sh" => ActionScriptRef::Found(
            "docker build --build-arg API_SECRET=1 .\n./leaf.sh\n".to_owned(),
        ),
        "dir_hit/leaf.sh" => {
            ActionScriptRef::Found("docker build --build-arg API_SECRET=1 .\n".to_owned())
        }
        _ => ActionScriptRef::Missing,
    };
    let wrapper_out = check_workflow_yaml(
        ".github/workflows/wrap.yml",
        wrapper_wf,
        false,
        Unanalyzable::Report,
        &opts,
        &wrapper_loader,
    );
    assert_eq!(wrapper_out.findings.len(), 4, "{:?}", wrapper_out.findings);
    assert_eq!(
        wrapper_out
            .findings
            .iter()
            .filter(|f| f.file == "wrap.sh")
            .count(),
        1
    );
    assert!(wrapper_out
        .findings
        .iter()
        .any(|f| f.file == "dir_hit/leaf.sh"));

    let chain_wf =
        "on: push\njobs:\n  deep:\n    runs-on: ubuntu-latest\n    steps:\n      - run: ./s0.sh\n";
    let chain_loader = |path: &str| {
        let idx: usize = path
            .strip_prefix('s')
            .and_then(|s| s.strip_suffix(".sh"))
            .and_then(|n| n.parse().ok())
            .unwrap_or(99);
        ActionScriptRef::Found(format!("./s{}.sh\n", idx + 1))
    };
    let chain_out = check_workflow_yaml(
        ".github/workflows/deep.yml",
        chain_wf,
        false,
        Unanalyzable::Report,
        &opts,
        &chain_loader,
    );
    assert!(chain_out
        .findings
        .iter()
        .any(|f| f.message.contains("traversal limit")));
}
