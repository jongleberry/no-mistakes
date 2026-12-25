use super::*;

fn case_root(name: &str) -> std::path::PathBuf {
    fixture_root("fixture").join("cases").join(name)
}

#[test]
fn no_mistakes_preset_reports_unmatched_dockerfile_globs() {
    let root = case_root("no-mistakes-dockerfile-glob-missing");
    let path = root.join(".no-mistakes.yml");
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let findings = check_with_files(&root, &config, std::slice::from_ref(&path)).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].message,
        ".no-mistakes.yml: config path `missing/**/Dockerfile` from `rules[1].options.dockerfileGlobs[0]` does not exist; correct the path, or remove the entry if the file is gone for good"
    );
}

#[test]
fn no_mistakes_preset_matches_container_policy_dockerfile_globs() {
    let root = case_root("no-mistakes-dockerfile-glob-parity");
    let files = listed(
        &root,
        &[
            ".no-mistakes.yml",
            "docker/Dockerfile.a",
            "docker/Dockerfile",
        ],
    );
    let config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();

    let path_findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(path_findings.len(), 1, "{path_findings:?}");
    assert_eq!(path_findings[0].target.as_deref(), Some("docker"));

    let policy_findings =
        crate::codebase::rules::container_image_policy::check_with_files(&root, &config, &files)
            .unwrap();
    assert_eq!(policy_findings.len(), 1, "{policy_findings:?}");
    assert_eq!(policy_findings[0].file, "docker/Dockerfile.a");
}

#[test]
fn unknown_presets_are_rejected() {
    let root = fixture_root("presets-fail");
    let files = listed(&root, &[".oxlintrc.json", "knip.jsonc"]);
    let error = check_with_files(&root, &config("presets: [typo]"), &files).unwrap_err();
    assert!(
        error.to_string().contains("unsupported preset(s): typo"),
        "{error:#}"
    );
}

#[test]
fn no_mistakes_preset_only_extracts_rule_aware_path_options() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: workspace-package-cycles
    options:
      allowlist: ["@x/domain -> @x/api -> @x/domain"]
  - rule: package-json-workspace-coverage
    options:
      packageRoots: [packages]
      allowlist: [packages/allowed/package.json]
"#,
    )
    .unwrap();

    let extracted = crate::codebase::rules::no_mistakes_config::paths::references(&config, false);
    let values: Vec<_> = extracted
        .into_iter()
        .map(|reference| reference.value)
        .collect();
    assert_eq!(
        values,
        vec!["packages", "packages/allowed/package.json"],
        "workspace cycle identities are not paths"
    );
}

#[test]
fn no_mistakes_preset_extracts_documented_rule_option_paths() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: shellcheck-runner
    options:
      shellFiles: [scripts/check.sh]
      shebangDirs: [scripts]
      skillsLockfile: skills.lock
  - rule: package-json-workspace-coverage
    options:
      packageRoots: [packages]
  - rule: pnpm-release-age-policy
    options:
      workspaceYaml: pnpm-workspace.yaml
      dependabotPath: .github/dependabot.yml
      lockfilePath: pnpm-lock.yaml
  - rule: tsconfig-file-coverage
    options:
      allow: [{ path: scripts/generate.ts, reason: generated }]
      auxiliaryConfigs: [{ path: tsconfig.tools.json, reason: tools }]
  - rule: strict-package-layout
    options:
      packages: [{ root: packages }]
"#,
    )
    .unwrap();

    let extracted = crate::codebase::rules::no_mistakes_config::paths::references(&config, false);
    let values: Vec<_> = extracted
        .into_iter()
        .map(|reference| reference.value)
        .collect();
    assert_eq!(
        values,
        vec![
            "scripts/check.sh",
            "scripts",
            "skills.lock",
            "packages",
            "pnpm-workspace.yaml",
            ".github/dependabot.yml",
            "pnpm-lock.yaml",
            "scripts/generate.ts",
            "tsconfig.tools.json",
            "packages",
        ]
    );
}

#[test]
fn no_mistakes_preset_preserves_dockerfile_glob_spellings() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: container-image-policy
    options:
      allowedRegistries: [ghcr.io]
      dockerfileGlobs: ["Dockerfile ", "!missing/**/Dockerfile"]
"#,
    )
    .unwrap();

    let values: Vec<_> =
        crate::codebase::rules::no_mistakes_config::paths::references(&config, false)
            .into_iter()
            .map(|reference| reference.value)
            .collect();
    assert_eq!(values, vec!["Dockerfile ", "!missing/**/Dockerfile"]);
}

#[test]
fn preset_scanning_surfaces_parse_and_glob_errors() {
    // Invalid sgconfig and workflow YAML findings are in the check JSON snapshot.
    // These inputs return configuration errors instead of a rule report.
    let bad_glob = case_root("pnpm-filter-bad-glob");
    let workflow = bad_glob.join(".github/workflows/check.yml");
    assert!(check_with_files(
        &bad_glob,
        &config("presets: [pnpm-workspace-filters]"),
        std::slice::from_ref(&workflow),
    )
    .is_err());

    let syncpack_root = case_root("syncpack-bad-glob");
    let syncpack = syncpack_root.join(".syncpackrc.json");
    assert!(check_with_files(
        &syncpack_root,
        &config("presets: [syncpack]"),
        std::slice::from_ref(&syncpack),
    )
    .is_err());

    let no_mistakes_root = case_root("no-mistakes-bad-glob");
    let no_mistakes_path = no_mistakes_root.join(".no-mistakes.yml");
    let mut no_mistakes_config = config("presets: [no-mistakes]");
    no_mistakes_config.rules.push(RuleDef {
        rule: "package-json-workspace-coverage".to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("packageRoots: ['{']").unwrap(),
        ..Default::default()
    });
    assert!(check_with_files(
        &no_mistakes_root,
        &no_mistakes_config,
        std::slice::from_ref(&no_mistakes_path),
    )
    .is_err());
}
