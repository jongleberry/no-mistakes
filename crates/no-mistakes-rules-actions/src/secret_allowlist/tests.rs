use super::{
    check_source, compile_options, unresolved, validate_options, LocalAction, Options, RULE_ID,
};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use std::collections::BTreeMap;

fn none_action(_: &str) -> LocalAction {
    LocalAction::Missing
}

#[test]
fn empty_and_unlisted_workflows_report_nothing() {
    let empty = compile_options(&Options::default()).unwrap();
    assert!(empty.is_empty());
    let wf = "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    env:\n      TOKEN: ${{ secrets.MY_SECRET }}\n";
    let out = check_source(
        ".github/workflows/ci.yml",
        wf,
        Unanalyzable::Report,
        &empty,
        &none_action,
    );
    assert!(out.findings.is_empty());

    let listed = compile_options(&Options {
        allowed: BTreeMap::from([(".github/workflows/other.yml".to_owned(), vec![])]),
        built_in_exemptions: None,
    })
    .unwrap();
    let out = check_source(
        ".github/workflows/ci.yml",
        wf,
        Unanalyzable::Report,
        &listed,
        &none_action,
    );
    assert!(out.findings.is_empty());
}

#[test]
fn reports_disallowed_secrets_across_env_with_run_if_and_exempts_github_token() {
    let compiled = compile_options(&Options {
        allowed: BTreeMap::from([
            (".github/workflows/ci.yml".to_owned(), vec![]),
            (
                ".github/workflows/ci.yml#deploy".to_owned(),
                vec!["CF_TOKEN".to_owned()],
            ),
        ]),
        built_in_exemptions: None,
    })
    .unwrap();
    let wf = "\
on: push
env:
  WF: ${{ secrets.WF_SECRET }}
jobs:
  build:
    if: secrets.IF_SECRET != ''
    runs-on: ubuntu-latest
    env:
      A: ${{ secrets.X }}
      GH: ${{ secrets.GITHUB_TOKEN }}
    steps:
      - uses: actions/checkout@v4
        with:
          if: ${{ secrets.WITH_IF }}
          token: ${{ secrets.X }}
      - run: |
          echo ok
          echo ${{ secrets['X'] }}
  deploy:
    runs-on: ubuntu-latest
    env:
      CF: ${{ secrets.cf_token }}
      BAD: ${{ secrets.OTHER }}
";
    let out = check_source(
        ".github/workflows/ci.yml",
        wf,
        Unanalyzable::Report,
        &compiled,
        &none_action,
    );
    let pairs: Vec<_> = out
        .findings
        .iter()
        .map(|f| (f.target.as_deref().unwrap_or(""), f.line))
        .collect();
    assert_eq!(
        pairs,
        [
            ("build", 3),
            ("build", 6),
            ("build", 9),
            ("build", 14),
            ("build", 15),
            ("build", 18),
            ("deploy", 3),
            ("deploy", 23),
        ]
    );
    assert!(out.findings.iter().all(|f| f.rule == RULE_ID));
}

#[test]
fn reusable_calls_composite_actions_and_uncertain_shapes() {
    let compiled = compile_options(&Options {
        allowed: BTreeMap::from([(".github/workflows/ci.yml".to_owned(), vec!["OK".to_owned()])]),
        built_in_exemptions: Some(vec![]),
    })
    .unwrap();
    let wf = "\
on: push
x-anchor: &anchor
  runs-on: ubuntu-latest
jobs:
  call-inherit:
    uses: ./.github/workflows/sub.yml
    secrets: inherit
  call-map:
    uses: ./.github/workflows/sub.yml
    secrets:
      A: ${{ secrets.OK }}
      B: ${{ secrets.GITHUB_TOKEN }}
  call-expr:
    uses: ./.github/workflows/sub.yml
    secrets: ${{ inputs.s }}
  call-none:
    uses: ./.github/workflows/sub.yml
  comp:
    runs-on: ubuntu-latest
    steps:
      - uses: ./.github/actions/a
      - uses: ./.github/actions/unreadable
      - uses: ./.github/actions/docker
  dyn-ref:
    runs-on: ubuntu-latest
    env:
      D: ${{ secrets[inputs.k] }}
      W: ${{ toJSON(secrets) }}
      U: ${{ secrets.OK
  merged:
    <<: *anchor
";
    let loader = |uses: &str| {
        match uses {
        "./.github/actions/a" => LocalAction::Found {
            rel: ".github/actions/a/action.yml".to_owned(),
            source: "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/b\n    - run: echo ${{ secrets.FROM_A }}\n".to_owned(),
        },
        "./.github/actions/b" => LocalAction::Found {
            rel: ".github/actions/b/action.yml".to_owned(),
            source: "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a\n    - run: echo ${{ secrets.FROM_B }}\n".to_owned(),
        },
        "./.github/actions/unreadable" => LocalAction::Unreadable {
            rel: ".github/actions/unreadable/action.yml".to_owned(),
            error: "invalid utf-8".to_owned(),
        },
        "./.github/actions/docker" => LocalAction::Found {
            rel: ".github/actions/docker/action.yml".to_owned(),
            source: "runs:\n  using: docker\n  image: Dockerfile\n".to_owned(),
        },
        _ => LocalAction::Missing,
    }
    };
    let out = check_source(
        ".github/workflows/ci.yml",
        wf,
        Unanalyzable::Advise,
        &compiled,
        &loader,
    );
    assert!(out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("call-inherit")
            && f.message.contains("secrets: inherit")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.target.as_deref() == Some("call-map") && f.message.contains("GITHUB_TOKEN")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.file == ".github/actions/a/action.yml" && f.message.contains("FROM_A")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.file == ".github/actions/b/action.yml" && f.message.contains("FROM_B")));
    assert!(out.advisories.len() >= 5, "{:?}", out.advisories);
    assert_eq!(unresolved("a.yml", 4, "j", "r").line, 4);
}

#[test]
fn edge_yaml_shapes_and_option_validation() {
    let compiled = compile_options(&Options {
        allowed: BTreeMap::from([(".github/workflows/ci.yml".to_owned(), vec![])]),
        built_in_exemptions: None,
    })
    .unwrap();
    for bad_wf in [
        "jobs: [\n",
        "- item\n",
        "on: push\n",
        "jobs: []\n",
        "x-root: &r\n  k: v\n123: bad\n<<: *r\njobs:\n  <<: *r\n  1: {}\n  a: scalar\n",
    ] {
        let out = check_source(
            ".github/workflows/ci.yml",
            bad_wf,
            Unanalyzable::Report,
            &compiled,
            &none_action,
        );
        assert!(!out.findings.is_empty(), "{bad_wf:?}");
    }

    let job_only = compile_options(&Options {
        allowed: BTreeMap::from([(".github/workflows/ci.yml#only".to_owned(), vec![])]),
        built_in_exemptions: None,
    })
    .unwrap();
    let job_only_out = check_source(
        ".github/workflows/ci.yml",
        "x-root: &r\n  k: v\n<<: *r\njobs:\n  other:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ${{ secrets.IGNORED }}\n",
        Unanalyzable::Report,
        &job_only,
        &none_action,
    );
    assert!(job_only_out
        .findings
        .iter()
        .any(|f| f.message.contains("workflow merge")));

    assert!(validate_options(&Options {
        allowed: BTreeMap::from([(
            ".github/workflows/ci.yml".to_owned(),
            vec!["BAD-NAME".to_owned()]
        )]),
        built_in_exemptions: None,
    })
    .is_err());
    assert!(validate_options(&Options {
        allowed: BTreeMap::from([(
            ".github/workflows/ci.yml".to_owned(),
            vec!["DUP".to_owned(), "dup".to_owned()]
        )]),
        built_in_exemptions: None,
    })
    .is_err());
    for bad_key in [
        "",
        " .github/workflows/ci.yml",
        "ci.yml",
        ".github/workflows/sub/ci.yml#job",
        ".github/workflows/ci.yml#bad job",
    ] {
        assert!(
            validate_options(&Options {
                allowed: BTreeMap::from([(bad_key.to_owned(), vec![])]),
                built_in_exemptions: None,
            })
            .is_err(),
            "{bad_key:?}"
        );
    }
    assert!(validate_options(&Options {
        allowed: BTreeMap::from([(".github/workflows/build#linux.yml".to_owned(), vec![])]),
        built_in_exemptions: None,
    })
    .is_ok());
}

#[test]
fn folded_scalars_escapes_and_mixed_case_composite() {
    let compiled = compile_options(&Options {
        allowed: BTreeMap::from([(
            ".github/workflows/ci.yml".to_owned(),
            vec!["ALLOWED".to_owned()],
        )]),
        built_in_exemptions: None,
    })
    .unwrap();
    let wf = "\
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: ./.github/actions/mixed
      - uses: ./.github/actions/missing
      - run: >-
          echo \"${{ secrets.FIRST }}\"
          echo \"${{ secrets.SECOND }}\"
      - run: \"${{ secrets.BAD\\u005fESC }}\"
      - run: '${{ secrets[''ALLOWED''] }} ${{ secrets[''DISALLOWED''] }}'
      - run: 'echo ok
          ${{ secrets[''MULTI''] }}'
";
    let loader = |uses: &str| {
        match uses {
        "./.github/actions/mixed" => LocalAction::Found {
            rel: ".github/actions/mixed/action.yml".to_owned(),
            source: "runs:\n  using: Composite\n  steps:\n    - run: echo \"${{ secrets.MIXED }}\"\n      shell: bash\n".to_owned(),
        },
        "./.github/actions/missing" => LocalAction::Unresolved {
            error: "missing".to_owned(),
        },
        _ => LocalAction::Missing,
    }
    };
    let out = check_source(
        ".github/workflows/ci.yml",
        wf,
        Unanalyzable::Advise,
        &compiled,
        &loader,
    );
    let first = out
        .findings
        .iter()
        .find(|f| f.message.contains("FIRST"))
        .unwrap();
    let second = out
        .findings
        .iter()
        .find(|f| f.message.contains("SECOND"))
        .unwrap();
    assert_eq!(first.line, 9);
    assert_eq!(second.line, 10);
    assert!(out.findings.iter().any(|f| f.message.contains("BAD_ESC")));
    assert!(!out.findings.iter().any(|f| f.message.contains("`ALLOWED`")));
    assert!(out
        .findings
        .iter()
        .any(|f| f.message.contains("`DISALLOWED`")));
    let multi = out
        .findings
        .iter()
        .find(|f| f.message.contains("`MULTI`"))
        .unwrap();
    assert_eq!(multi.line, 14);
    assert!(out
        .findings
        .iter()
        .any(|f| f.file == ".github/actions/mixed/action.yml" && f.message.contains("MIXED")));
    assert_eq!(out.advisories.len(), 1);
    assert_eq!(out.advisories[0].line, 7);
}

#[test]
fn inherited_workflow_env_follows_job_policies_and_tightened_overrides() {
    let compile = |entries: &[(&str, &[&str])]| {
        compile_options(&Options {
            allowed: entries
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.iter().map(|s| (*s).to_owned()).collect()))
                .collect(),
            built_in_exemptions: None,
        })
        .unwrap()
    };
    let pairs_of = |cfg: &super::CompiledOptions, wf: &str| -> Vec<(String, usize)> {
        check_source(
            ".github/workflows/ci.yml",
            wf,
            Unanalyzable::Report,
            cfg,
            &none_action,
        )
        .findings
        .into_iter()
        .map(|f| (f.target.unwrap_or_default(), f.line))
        .collect()
    };
    let job_only = compile(&[
        (".github/workflows/ci.yml#build", &["OK"]),
        (".github/workflows/ci.yml#call", &[]),
        (".github/workflows/ci.yml#overridden", &["OK"]),
    ]);
    let wf_job_only = "\
on: push
env:
  GOOD: ${{ secrets.OK }}
  GH: ${{ secrets.GITHUB_TOKEN }}
  BAD: ${{ secrets.DISALLOWED }}
jobs:
  build: { runs-on: ubuntu-latest }
  call: { uses: ./.github/workflows/sub.yml }
  overridden: { runs-on: ubuntu-latest, env: { BAD: disabled } }
  other: { runs-on: ubuntu-latest, env: { X: '${{ secrets.IGNORED }}' } }
";
    assert_eq!(
        pairs_of(&job_only, wf_job_only),
        vec![("build".to_owned(), 5), ("overridden".to_owned(), 5)]
    );
    assert_eq!(
        pairs_of(
            &job_only,
            "on: push\nenv: ${{ secrets.SCALAR }}\njobs:\n  build: { runs-on: ubuntu-latest }\n"
        ),
        vec![("build".to_owned(), 2)]
    );
    assert_eq!(
        pairs_of(&job_only, "on: push\nx-e: &e { A: 1 }\nenv:\n  <<: *e\njobs:\n  build: { runs-on: ubuntu-latest }\n"),
        vec![("build".to_owned(), 4)]
    );

    let tightened = compile(&[
        (".github/workflows/ci.yml", &["WF_OK"]),
        (".github/workflows/ci.yml#build", &[]),
        (".github/workflows/ci.yml#overridden", &[]),
    ]);
    let wf_tightened = "\
on: push
env:
  WF: ${{ secrets.WF_OK }}
  BAD: ${{ secrets.BOTH_BAD }}
  GH: ${{ secrets.GITHUB_TOKEN }}
  DYN: ${{ secrets[inputs.k] }}
jobs:
  build: { runs-on: ubuntu-latest }
  overridden: { runs-on: ubuntu-latest, env: { WF: disabled } }
";
    assert_eq!(
        pairs_of(&tightened, wf_tightened),
        vec![
            ("build".to_owned(), 3),
            ("build".to_owned(), 4),
            ("build".to_owned(), 6),
            ("overridden".to_owned(), 3),
            ("overridden".to_owned(), 4),
            ("overridden".to_owned(), 6),
        ]
    );

    let widened = compile(&[
        (".github/workflows/ci.yml", &[]),
        (".github/workflows/ci.yml#build", &["DEPLOY"]),
    ]);
    assert!(pairs_of(
        &widened,
        "on: push\nenv:\n  T: ${{ secrets.DEPLOY }}\njobs:\n  build: { runs-on: ubuntu-latest }\n"
    )
    .is_empty());
}

#[test]
fn composite_nesting_beyond_max_depth_reports_unanalyzable() {
    let compiled = compile_options(&Options {
        allowed: BTreeMap::from([(".github/workflows/ci.yml".to_owned(), vec![])]),
        built_in_exemptions: None,
    })
    .unwrap();
    let wf = "\
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: ./.github/actions/a0
";
    let loader = |uses: &str| {
        let Some(idx) = uses
            .strip_prefix("./.github/actions/a")
            .and_then(|s| s.parse::<usize>().ok())
        else {
            return LocalAction::Missing;
        };
        let next = idx + 1;
        LocalAction::Found {
            rel: format!(".github/actions/a{idx}/action.yml"),
            source: format!(
                "runs:\n  using: composite\n  steps:\n    - uses: ./.github/actions/a{next}\n"
            ),
        }
    };
    let out = check_source(
        ".github/workflows/ci.yml",
        wf,
        Unanalyzable::Report,
        &compiled,
        &loader,
    );
    assert!(
        out.findings
            .iter()
            .any(|f| f.file == ".github/actions/a7/action.yml"
                && f.message.contains("maximum depth")),
        "{:?}",
        out.findings
    );
}
