use super::dockerfile::scan_dockerfile_source;
use super::dockerfile_expand::{eval_var_expr, ArgScope, ArgValue};
use super::dockerfile_param::expand_param_value;
use super::options::{compile, validate_rule, Options};
use super::policy::{evaluate_image, registry_allowed};
use super::*;
use crate::codebase::ts_source::FileInventory;
use crate::config::v2::{schema::RuleDef, Unanalyzable};
use std::sync::Arc;

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn rule_def(options: serde_json::Value) -> RuleDef {
    serde_json::from_value(serde_json::json!({
        "rule": RULE_ID,
        "scope": "repository",
        "options": options
    }))
    .unwrap()
}

pub(super) fn compiled(registries: &[&str], require_digest: bool) -> options::CompiledOptions {
    compile(Options {
        allowed_registries: registries.iter().map(|s| (*s).to_owned()).collect(),
        require_digest,
        allowed_expressions: vec!["${{ matrix.approved }}".to_owned()],
        dockerfile_globs: vec!["**/Dockerfile".to_owned(), "**/Dockerfile.*".to_owned()],
        exclude_paths: Vec::new(),
    })
    .unwrap()
}

#[test]
fn options_validation_accepts_valid_and_rejects_invalid_inputs() {
    let mut opts = Options::default();
    opts.allowed_registries.push("ghcr.io".to_owned());
    opts.dockerfile_globs = vec!["./docker/Dockerfile".to_owned()];
    opts.exclude_paths = vec!["./docker/vendor/**".to_owned()];
    let opts = compile(opts).unwrap();
    assert!(opts.dockerfile_globs.is_match("docker/Dockerfile"));
    assert!(!opts.dockerfile_globs.is_match("nested/docker/Dockerfile"));
    assert!(opts.exclude_paths.is_match("docker/vendor/Dockerfile"));

    assert!(validate_rule(&rule_def(serde_json::json!({
        "allowedRegistries": ["ghcr.io/acme/"],
        "requireDigest": true,
        "allowedExpressions": ["${{ matrix.image }}"],
        "dockerfileGlobs": ["**/Dockerfile", "docker/*.Dockerfile"],
        "excludePaths": ["docker/legacy/**"]
    })))
    .is_ok());
    assert!(validate_rule(&rule_def(serde_json::json!({
        "allowedRegistries": ["ghcr.io"],
        "dockerfileGlobs": []
    })))
    .is_ok());

    for invalid in [
        serde_json::json!({}),
        serde_json::json!({ "allowedRegistries": [] }),
        serde_json::json!({ "allowedRegistries": ["  "] }),
        serde_json::json!({ "allowedRegistries": ["https://ghcr.io"] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "allowedExpressions": [" "] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "dockerfileGlobs": [" "] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "dockerfileGlobs": ["[bad"] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "excludePaths": ["[bad"] }),
        serde_json::json!({ "allowedRegistries": ["ghcr.io/"], "unknownField": true }),
    ] {
        assert!(validate_rule(&rule_def(invalid.clone())).is_err(), "{invalid}");
    }
}

#[test]
fn policy_registry_prefix_boundaries_and_digest_pinning() {
    assert!(registry_allowed("ghcr.io/org/app:1", &["ghcr.io".into()]));
    assert!(registry_allowed("GHCR.IO/org/app:1", &["ghcr.io".into()]));
    assert!(!registry_allowed("ghcr.io.evil.com/org/app:1", &["ghcr.io".into()]));
    assert!(!registry_allowed("ghcr.io:latest", &["ghcr.io".into()]));

    let path_allow = vec!["ghcr.io/acme".to_owned()];
    assert!(registry_allowed("ghcr.io/acme/api:1", &path_allow));
    assert!(registry_allowed("ghcr.io/acme:1", &path_allow));
    assert!(registry_allowed(&format!("ghcr.io/acme@sha256:{DIGEST}"), &path_allow));
    assert!(!registry_allowed("ghcr.io/acme-evil/api:1", &path_allow));

    let slash_allow = vec!["ghcr.io/acme/".to_owned()];
    assert!(registry_allowed("ghcr.io/acme/api:1", &slash_allow));
    assert!(!registry_allowed("ghcr.io/acme-evil/api:1", &slash_allow));

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    evaluate_image("f", 1, "`FROM`", "   ", &opts, Unanalyzable::Advise, &mut diag);
    assert_eq!(diag.advisories.len(), 1);
    evaluate_image("f", 2, "`container`", "${{ matrix.approved }}", &opts, Unanalyzable::Report, &mut diag);
    let no_digest_opts = compiled(&["ghcr.io/acme/"], false);
    evaluate_image("f", 3, "`FROM`", "ghcr.io/acme/api:1", &no_digest_opts, Unanalyzable::Report, &mut diag);
    assert!(diag.findings.is_empty());
}

#[test]
fn dockerfile_parsing_handles_args_expansions_multistage_copy_onbuild_and_errors() {
    let mut primary = ArgScope::default();
    primary.insert("EMPTY".into(), ArgValue::Known(String::new()));
    primary.insert("SET".into(), ArgValue::Known("v1".into()));
    let mut fallback = ArgScope::default();
    fallback.insert("GLOBAL".into(), ArgValue::Known("g1".into()));
    assert_eq!(eval_var_expr("EMPTY:-def", &primary, None).unwrap(), "def");
    assert_eq!(eval_var_expr("SET:-def", &primary, None).unwrap(), "v1");
    assert_eq!(eval_var_expr("EMPTY-def", &primary, None).unwrap(), "");
    assert_eq!(eval_var_expr("MISSING-def", &primary, None).unwrap(), "def");
    assert_eq!(eval_var_expr("SET:+alt", &primary, None).unwrap(), "alt");
    assert_eq!(eval_var_expr("EMPTY:+alt", &primary, None).unwrap(), "");
    assert_eq!(eval_var_expr("EMPTY+alt", &primary, None).unwrap(), "alt");
    assert_eq!(eval_var_expr("MISSING+alt", &primary, None).unwrap(), "");
    assert_eq!(eval_var_expr("GLOBAL", &primary, Some(&fallback)).unwrap(), "g1");
    assert!(eval_var_expr("MISSING", &primary, None).is_err());
    assert_eq!(expand_param_value("plain", &primary, None).unwrap(), "plain");
    assert_eq!(expand_param_value("$SET/x", &primary, None).unwrap(), "v1/x");
    assert_eq!(expand_param_value("${SET}/x", &primary, None).unwrap(), "v1/x");
    assert_eq!(expand_param_value("$-lit", &primary, None).unwrap(), "$-lit");
    assert!(expand_param_value("${UNCLOSED", &primary, None).is_err());

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let source = format!(
        concat!(
            "ARG REG=\"ghcr.io/acme\"\n",
            "ARG TAG='22'\n",
            "ARG EMPTY_ARG\n",
            "ARG TOOL=${{REG}}/tool:${{TAG}}@sha256:{digest}\n",
            "FROM ${{REG}}/node:${{EMPTY_ARG:-22}}@sha256:{digest} AS Builder\n",
            "ARG TOOL\n",
            "ARG STAGE_UNSET\n",
            "COPY --from=$TOOL /bin/tool /bin/tool\n",
            "COPY --from=$STAGE_UNSET /bin/x /bin/x\n",
            "ONBUILD COPY --from=ubuntu:24.04 /bin/y /bin/y\n",
            "FROM SCRATCH\n",
            "COPY --from=builder /app /app\n",
            "COPY --from=0 /out /out"
        ),
        digest = DIGEST
    );
    scan_dockerfile_source("Dockerfile", &source, &opts, Unanalyzable::Advise, &mut diag);
    assert_eq!(
        diag.advisories.len(),
        2,
        "expected variable COPY advisory; findings={:?}, advisories={:?}",
        diag.findings,
        diag.advisories
    );
    assert_eq!(
        diag.findings.len(),
        2,
        "expected ONBUILD ubuntu:24.04 registry + digest findings: {:?}",
        diag.findings
    );
    assert!(diag.findings.iter().all(|f| f.line == 10));

    let mut syntax_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile.broken",
        "FROM\nRUN echo ok\n",
        &opts,
        Unanalyzable::Advise,
        &mut syntax_diag,
    );
    assert_eq!(syntax_diag.advisories.len(), 1);
    assert_eq!(syntax_diag.advisories[0].line, 1);
}

#[test]
fn fixture_and_workflow_checks_cover_advise_custom_message_and_channels() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let config_dir = crate::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs");
    let mut default_cfg: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_dir.join("default.yml")).unwrap())
            .unwrap();
    let findings = check(&root, &default_cfg).unwrap();
    assert!(
        !findings.is_empty() && findings.iter().all(|f| !f.file.contains("excluded") && !f.file.contains("file-disabled")),
        "excluded and file-disabled files must not report: {:?}",
        findings
    );
    default_cfg.rules[0].message = Some("custom image policy error".into());
    let custom = check(&root, &default_cfg).unwrap();
    assert!(!custom.is_empty() && custom.iter().all(|f| f.message == "custom image policy error"));

    let advise_cfg: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_dir.join("advise.yml")).unwrap())
            .unwrap();
    let files = vec![
        root.join(".github/workflows/ci.yml"),
        root.join(".github/actions/release/action.yml"),
        root.join("Dockerfile"),
    ];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let diag =
        diagnostics_with_files_and_sources(&root, &advise_cfg, &files, &sources, false).unwrap();
    assert_eq!(
        diag.advisories.len(),
        2,
        "expected ci.yml expression + Dockerfile UNSET_TAG advisories: {:?}",
        diag.advisories
    );
    assert!(
        diag.findings.iter().all(|f| f.target.as_deref() != Some("unanalyzable")),
        "advise mode should route unanalyzable items to advisories: {:?}",
        diag.findings
    );
}

#[test]
fn dockerfile_handles_operator_in_word_quoted_from_forward_stage_and_arg_budget() {
    let mut scope = ArgScope::default();
    scope.insert("ENABLED".into(), ArgValue::Known("1".into()));
    assert_eq!(
        eval_var_expr("ENABLED+ghcr.io/acme/build-tool", &scope, None).unwrap(),
        "ghcr.io/acme/build-tool"
    );
    assert_eq!(
        expand_param_value("\"ghcr.io/acme/tool:1\"", &scope, None).unwrap(),
        "ghcr.io/acme/tool:1"
    );
    assert_eq!(
        expand_param_value("'ghcr.io/acme/tool:1'", &scope, None).unwrap(),
        "ghcr.io/acme/tool:1"
    );

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let source = format!(
        concat!(
            "FROM scratch AS first\n",
            "COPY --from=later_stage /out /out\n",
            "COPY --from=\"ghcr.io/acme/tool:1@sha256:{d}\" /bin/t /bin/t\n",
            "COPY --from='ubuntu:24.04' /bin/u /bin/u\n",
            "FROM ghcr.io/acme/base:1@sha256:{d} AS later_stage\n",
        ),
        d = DIGEST
    );
    scan_dockerfile_source("Dockerfile", &source, &opts, Unanalyzable::Advise, &mut diag);
    assert!(diag.advisories.is_empty(), "{:?}", diag.advisories);
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
    assert!(diag.findings.iter().all(|f| f.line == 4));

    let mut bomb = String::from("ARG A=");
    bomb.push_str(&"x".repeat(1024));
    bomb.push('\n');
    for i in 0..10 {
        let prev = if i == 0 {
            "A".to_owned()
        } else {
            format!("V{}", i - 1)
        };
        bomb.push_str(&format!("ARG V{i}=${prev}${prev}\n"));
    }
    bomb.push_str("FROM ghcr.io/acme/app:1\n");
    let mut bomb_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile.bomb", &bomb, &opts, Unanalyzable::Advise, &mut bomb_diag);
    assert_eq!(bomb_diag.advisories.len(), 1, "{:?}", bomb_diag.advisories);
    assert!(bomb_diag.advisories[0].message.contains("size budget"));
}

#[test]
fn onbuild_parent_alias_global_arg_redecl_and_workflow_normalization() {
    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let df = format!(
        concat!(
            "ARG REG=docker.io\n",
            "ARG REG\n",
            "FROM $REG/library/alpine:3.22\n",
            "FROM ghcr.io/acme/base:1@sha256:{d} AS ubuntu\n",
            "ONBUILD COPY --from=ubuntu /bin/sh /sh\n",
        ),
        d = DIGEST
    );
    scan_dockerfile_source("Dockerfile", &df, &opts, Unanalyzable::Advise, &mut diag);
    assert_eq!(diag.advisories.len(), 1, "{:?}", diag.advisories);
    assert_eq!(diag.findings.len(), 2, "{:?}", diag.findings);
    assert_eq!(diag.findings.iter().filter(|f| f.line == 3).count(), 2);
    assert_eq!(diag.advisories[0].line, 5);

    let wf = format!(
        concat!(
            "x-steps: &shared\n",
            "  - uses: docker://ubuntu:24.04\n",
            "jobs:\n",
            "  a:\n",
            "    container: docker://ghcr.io/acme/ci:1@sha256:{d}\n",
            "    services:\n",
            "      db:\n",
            "        image: docker://ghcr.io/acme/pg:16@sha256:{d}\n",
            "      disabled:\n",
            "        image: \"\"\n",
            "    steps: *shared\n",
        ),
        d = DIGEST
    );
    let (doc, _) = crate::codebase::yaml_document::Document::parse_with_comments(&wf);
    let mut wf_diag = AnalysisDiagnostics::default();
    super::workflow::scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &opts,
        Unanalyzable::Advise,
        &mut wf_diag, None,
    );
    assert!(wf_diag.advisories.is_empty(), "{:?}", wf_diag.advisories);
    assert_eq!(wf_diag.findings.len(), 2, "{:?}", wf_diag.findings);
    assert!(
        wf_diag.findings.iter().all(|f| f.line == 11),
        "aliased steps sequence must report on alias line 11: {:?}",
        wf_diag.findings
    );

    let huge = format!("docker://evil.io/{}:1", "a".repeat(600_000));
    let overflow_wf = format!("x-img: &big {huge}\njobs:\n  j:\n    container: *big\n");
    let (ov_doc, _) = crate::codebase::yaml_document::Document::parse_with_comments(&overflow_wf);
    let mut ov_diag = AnalysisDiagnostics::default();
    super::workflow::scan_document(
        &ov_doc,
        0,
        ".github/workflows/overflow.yml",
        &opts,
        Unanalyzable::Advise,
        &mut ov_diag, None,
    );
    assert!(ov_diag.findings.is_empty(), "overflowing aliased findings must not be retained: {:?}", ov_diag.findings);
    assert_eq!(ov_diag.advisories.len(), 1, "{:?}", ov_diag.advisories);
}

#[test]
fn yaml_images_stops_on_limit_resets_next_root_and_budgets_aliased_services() {
    use crate::codebase::rules::github_actions_workflow_files::yaml_images::{
        visit_images_from_root, ImageTraversal, ImageVisit, YamlImageEvent,
    };
    use crate::codebase::yaml_document::Document;

    let multi_root = concat!(
        "jobs:\n",
        "  first:\n",
        "    services:\n",
        "      a:\n",
        "        image: evil.io/a:1\n",
        "      b:\n",
        "        image: evil.io/b:1\n",
        "  second:\n",
        "    container: evil.io/c:1\n",
        "---\n",
        "jobs:\n",
        "  next_doc:\n",
        "    container: evil.io/d:1\n",
    );
    let (doc, _) = Document::parse_with_comments(multi_root);
    let mut seen = Vec::new();
    let mut limited_roots = Vec::new();
    visit_images_from_root(&doc, 0, ImageTraversal::ContainerPolicy { action: false }, |ev| match ev {
        YamlImageEvent::Image(item) => {
            seen.push((item.root_index, item.image.unwrap().to_owned()));
            if item.root_index == 0 {
                ImageVisit::Limited
            } else {
                ImageVisit::Continue
            }
        }
        YamlImageEvent::Limited { root_line } => {
            limited_roots.push(root_line);
            ImageVisit::Continue
        }
    });
    assert_eq!(
        seen,
        vec![
            (0, "evil.io/a:1".to_owned()),
            (1, "evil.io/d:1".to_owned()),
        ],
        "expected stop after first image in root 0 and reset for root 1"
    );
    assert_eq!(limited_roots.len(), 1);

    let wide_fields = (0..400).map(|i| format!("  k{i}: v\n")).collect::<String>();
    let aliased_svcs = format!(
        "x-svcs: &svcs\n{}jobs:\n{}",
        (0..250).map(|i| format!("  s{i}:\n    image: ghcr.io/acme/s:1@sha256:{DIGEST}\n")).collect::<String>(),
        (0..500).map(|j| format!("  j{j}:\n    services: *svcs\n")).collect::<String>(),
    );
    for (name, yaml) in [
        ("services", aliased_svcs),
        ("wide-job", format!("x-w: &w\n{wide_fields}jobs:\n{}", (0..400).map(|j| format!("  j{j}: *w\n")).collect::<String>())),
        ("wide-container", format!("x-w: &w\n{wide_fields}jobs:\n{}", (0..400).map(|j| format!("  j{j}:\n    container: *w\n")).collect::<String>())),
        ("wide-service", format!("x-w: &w\n{wide_fields}jobs:\n{}", (0..400).map(|j| format!("  j{j}:\n    services:\n      s: *w\n")).collect::<String>())),
    ] {
        let (doc, _) = Document::parse_with_comments(&yaml);
        let mut limited = false;
        visit_images_from_root(&doc, 0, ImageTraversal::ContainerPolicy { action: false }, |ev| {
            limited |= matches!(ev, YamlImageEvent::Limited { .. });
            ImageVisit::Continue
        });
        assert!(limited, "{name} alias expansion must hit traversal budget");
    }
}

#[test]
fn modifier_expansion_crlf_dockerhub_cache_and_error_paths() {
    assert!(registry_allowed("alpine:3.20", &["docker.io".into()]));
    assert!(registry_allowed("alpine:3.20", &["docker.io/library/".into()]));
    assert!(registry_allowed("myorg/app:1", &["docker.io".into()]));
    assert!(!registry_allowed("myorg/app:1", &["docker.io/library/".into()]));
    assert!(registry_allowed("index.docker.io/library/alpine:3.20", &["docker.io".into()]));
    assert!(registry_allowed("docker.io/alpine:3.20", &["docker.io/library/".into()]));
    assert!(registry_allowed("index.docker.io/alpine:3.20", &["docker.io/library/".into()]));
    assert!(registry_allowed("alpine:3.20", &["index.docker.io".into()]));
    assert!(registry_allowed("localhost:5000/app:1", &["localhost:5000".into()]));
    assert!(!registry_allowed("REGISTRY/acme/tool:1", &["docker.io".into()]));
    assert!(registry_allowed("REGISTRY/acme/tool:1", &["registry/acme/".into()]));

    let mut scope = ArgScope::default();
    scope.insert("BASE".into(), ArgValue::Known(format!("ghcr.io/acme/app:1@sha256:{DIGEST}")));
    scope.insert("BIG".into(), ArgValue::Known("a".repeat(40_000)));
    assert!(eval_var_expr("MISSING:-$BASE", &scope, None).unwrap().starts_with("ghcr.io/acme/"));
    assert!(eval_var_expr("MISSING:-${BASE}", &scope, None).unwrap().starts_with("ghcr.io/acme/"));
    assert!(eval_var_expr("MISSING:-$UNSET", &scope, None).is_err());
    assert!(eval_var_expr("123", &scope, None).is_err());
    assert!(eval_var_expr("BASE:=x", &scope, None).is_err());
    assert!(expand_param_value(&format!("'{}'", "x".repeat(70_000)), &scope, None).is_err());
    assert_eq!(expand_param_value("\"a\\\"b\\\\c\"", &scope, None).unwrap(), "a\"b\\c");
    assert!(eval_var_expr("A:-${A:-${A:-${A:-${A:-${A:-${A:-${A:-${A:-${A:-x}}}}}}}}}", &scope, None).is_err());

    let opts = compiled(&["ghcr.io/acme/"], true);
    let mut diag = AnalysisDiagnostics::default();
    let crlf_df = format!(
        "ARG ESC=\"ghcr.io/acme/app:1\\\"\"\r\nARG FLAG=\"\\$UNSET\"\r\nARG BASE=ghcr.io/acme/app:1@sha256:{DIGEST}\r\nFROM \\\r\n${{MISSING:-$BASE}}\r\nFROM ${{FLAG:+ghcr.io/acme/app:1@sha256:{DIGEST}}}\r\nFROM $UNSET_BASE\r\n"
    );
    scan_dockerfile_source("Dockerfile.crlf", &crlf_df, &opts, Unanalyzable::Advise, &mut diag);
    assert!(diag.findings.is_empty(), "{:?}", diag.findings);
    assert_eq!(diag.advisories.len(), 1, "{:?}", diag.advisories);
    assert_eq!(diag.advisories[0].line, 7);

    let no_digest = compiled(&["ghcr.io/acme/"], false);
    let mut quoted_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile.quoted", "FROM \"ghcr.io/acme/app:1\"\nFROM 'ghcr.io/acme/app:1'\nFROM ghcr.io/acme/app:1\n", &no_digest, Unanalyzable::Advise, &mut quoted_diag);
    let mut unres_diag = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile.unres", "ARG RAW=evil.io/tool:1\nARG IMAGE=${RAW#unused}\nFROM ${IMAGE:-ghcr.io/acme/safe:1}\n", &no_digest, Unanalyzable::Advise, &mut unres_diag);
    assert_eq!(unres_diag.advisories.len(), 1, "{:?}", unres_diag.advisories);
    let mut mod_q = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile.mq", "ARG FLAG=${UNSET:-''}\nFROM ${FLAG:+ghcr.io/acme/}${FLAG:-evil.io/}tool:1\n", &no_digest, Unanalyzable::Advise, &mut mod_q);
    assert_eq!(mod_q.findings.len(), 1, "{:?}", mod_q.findings);
    let mut mod_cont = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile.mc", "ARG FLAG=${UNSET:-\\\n}\nFROM ${FLAG:+ghcr.io/acme/}${FLAG:-evil.io/}tool:1\n", &no_digest, Unanalyzable::Advise, &mut mod_cont);
    assert_eq!(mod_cont.findings.len(), 1, "{:?}", mod_cont.findings);
    for arg in ["TARGETARCH", "TARGETSTAGE", "TARGETOSVERSION", "BUILDOSVERSION"] {
        let mut diag = AnalysisDiagnostics::default();
        let source = format!("FROM ${{{arg}:-ghcr.io/acme/tool:1}}\n");
        scan_dockerfile_source("Dockerfile.builtin", &source, &no_digest, Unanalyzable::Advise, &mut diag);
        assert!(diag.findings.is_empty() && diag.advisories.len() == 1, "{arg}: {:?} {:?}", diag.findings, diag.advisories);
    }
    let mut plat_def = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile.platdef", "ARG TARGETSTAGE=release\nFROM ghcr.io/acme/tool-${TARGETSTAGE}:1\n", &no_digest, Unanalyzable::Advise, &mut plat_def);
    assert!(plat_def.findings.is_empty() && plat_def.advisories.is_empty(), "{:?} {:?}", plat_def.findings, plat_def.advisories);
    assert!(quoted_diag.findings.is_empty() && quoted_diag.advisories.is_empty(), "{:?} {:?}", quoted_diag.findings, quoted_diag.advisories);

    let big_str = "x".repeat(60_000);
    for src in [
        format!("ARG Q='{big_str}{big_str}'\n"),
        format!("ARG A={big_str}\nARG B={big_str}\nARG C={big_str}\nARG D={big_str}\nARG E={big_str}\nFROM scratch\n"),
        format!("ARG BIG={big_str}\nFROM $BIG$BIG\nFROM alpine:3.20\n"),
        format!("ARG BIG={big_str}\nFROM scratch\nCOPY --from=$BIG$BIG /a /b\n"),
    ] {
        let mut d = AnalysisDiagnostics::default();
        scan_dockerfile_source("Dockerfile.lim", &src, &opts, Unanalyzable::Advise, &mut d);
        assert_eq!(d.advisories.len(), 1, "{:?}", d.advisories);
    }

    let pinned_root = crate::test_support::rule_fixture_root("github-actions-pinned-hash");
    let malformed = pinned_root.join("malformed/.github/workflows/malformed.yml");
    let many_comments = pinned_root.join("cases/many-comments/.github/workflows/ci.yml");
    let missing_wf = pinned_root.join("missing/.github/workflows/nope.yml");
    let missing_df = pinned_root.join("missing/Dockerfile");
    let paths = vec![malformed.clone(), many_comments.clone(), missing_wf.clone(), missing_df.clone()];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    for (p, r) in [(&malformed, ".github/workflows/malformed.yml"), (&many_comments, ".github/workflows/ci.yml"), (&missing_wf, ".github/workflows/nope.yml")] {
        let d = super::workflow::scan_workflow_file(&pinned_root, p, r, &sources, &opts, Unanalyzable::Advise);
        assert!(!d.advisories.is_empty(), "expected advisory for {r}");
    }
    let df_d = super::dockerfile::scan_dockerfile(&pinned_root, &missing_df, "Dockerfile", &sources, &opts, Unanalyzable::Advise);
    assert_eq!(df_d.advisories.len(), 1);
    let clean_wf = format!("x-img: &ok \"ghcr.io/acme/ci:1@sha256:{DIGEST}   \"\njobs:\n  a:\n    container: *ok\n  b:\n    container: *ok\n  c:\n    container: \"\"\n  d:\n    container:\n      image: \"docker://\"\n");
    let (cdoc, _) = crate::codebase::yaml_document::Document::parse_with_comments(&clean_wf);
    let mut cdiag = AnalysisDiagnostics::default();
    super::workflow::scan_document(&cdoc, 0, ".github/workflows/clean.yml", &opts, Unanalyzable::Advise, &mut cdiag, None);
    assert!(cdiag.findings.is_empty() && cdiag.advisories.is_empty(), "{:?} {:?}", cdiag.findings, cdiag.advisories);
    let edge_wf = "x-e: &e ${{ matrix.unlisted }}\njobs:\n  a:\n    services: ${{ matrix.svcs }}\n  b:\n    services:\n      cache: redis:7\n  c:\n    container: *e\n  d:\n    container: *e\n  e:\n    container: 123\n  f:\n    container:\n      image: true\n  g:\n    container: null\n";
    let (edoc, _) = crate::codebase::yaml_document::Document::parse_with_comments(edge_wf);
    let mut ediag = AnalysisDiagnostics::default();
    super::workflow::scan_document(&edoc, 0, ".github/workflows/edge.yml", &opts, Unanalyzable::Advise, &mut ediag, None);
    assert_eq!(ediag.findings.iter().map(|finding| finding.line).collect::<Vec<_>>(), [7, 7, 16, 16]);
    assert_eq!(ediag.advisories.len(), 4, "{:?}", ediag.advisories);
    let mut idiag = AnalysisDiagnostics::default();
    super::workflow::scan_document(&edoc, 0, ".github/workflows/edge.yml", &opts, Unanalyzable::Ignore, &mut idiag, None);
    assert_eq!(idiag.findings, ediag.findings);
    assert!(idiag.advisories.is_empty(), "{:?}", idiag.advisories);
}
