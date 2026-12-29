#[test]
fn schema_path_options_collect_only_declared_path_fields() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
projects:
  app: { root: apps/app }
  root: { root: . }
  all: { root: apps/all }
testPlan:
  vitest:
    fullSuiteTriggers:
      projects:
        app: { paths: [src/**/*.ts, "!src/generated/**"], targets: [web] }
        root: [root/**/*.ts]
        all: true
      triggers:
        - { name: config, paths: [config/**/*.ts, "!config/generated/**"] }
rules:
  - rule: csharp-max-lines-per-file
    options: { roots: [src, 42], testRoots: tests/**/*.cs }
  - rule: swift-max-lines-per-file
    options: { roots: [Sources], testRoots: "**/Specs/**" }
  - rule: doc-consistency
    options: { requiredFiles: [README.md, ""], requiredSubstrings: [{ file: docs/a.md }, { file: 42 }] }
  - rule: file-extension-policy
    options: { allowlist: allow.txt, scopes: [{ path: web }] }
  - rule: forbidden-dependencies
    options: { roots: src, forbiddenFiles: banned.ts }
  - rule: forbidden-workspace-closure
    options: { lockfile: pnpm-lock.yaml }
  - rule: nextjs-redirect-destinations
    options: { configPath: next.config.ts, appRoot: app }
  - rule: package-json-workspace-coverage
    options: { packageRoots: packages, allowlist: packages/a/package.json }
  - rule: pnpm-release-age-policy
    options: { workspaceYaml: pnpm-workspace.yaml, dependabotPath: .github/dependabot.yml, lockfilePath: pnpm-lock.yaml }
  - rule: shellcheck-runner
    options: { shellFiles: script.sh, shebangDirs: bin, skillsLockfile: skills.lock }
  - rule: strict-package-layout
    options: { packages: [{ root: packages/a }] }
  - rule: tsconfig-alias-folder-mapping
    options: { tsconfig: tsconfig.json, baseDir: src }
  - rule: tsconfig-file-coverage
    options: { allow: [{ path: src/a.ts }], auxiliaryConfigs: [{ path: tsconfig.test.json }] }
  - rule: doc-consistency
    options:
      bannedPatterns:
        - pattern: PIN
        - files: ["docs/**/*.md", ""]
        - files: docs/*.md
  - rule: doc-consistency
    options: { bannedPatterns: true }
"#,
    )
    .unwrap();
    let refs = super::paths::references(&config, false);
    let fields: Vec<_> = refs
        .iter()
        .map(|reference| reference.field.as_str())
        .collect();
    for field in [
        "rules[0].options.roots[0]",
        "rules[1].options.roots[0]",
        "rules[1].options.testRoots[0]",
        "rules[2].options.requiredSubstrings[0].file",
        "rules[6].options.appRoot[0]",
        "rules[8].options.dependabotPath[0]",
        "rules[11].options.baseDir[0]",
        "rules[12].options.auxiliaryConfigs[0].path",
        "rules[13].options.bannedPatterns[1].files[0]",
        "rules[13].options.bannedPatterns[2].files[0]",
    ] {
        assert!(fields.contains(&field), "missing {field}: {fields:?}");
    }
    assert!(
        !fields
            .iter()
            .any(|field| field.contains("bannedPatterns[0]")),
        "an entry without files is not a path: {fields:?}"
    );
}

#[test]
fn forbidden_dependency_paths_keep_globs_and_nested_exception_locations() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: forbidden-dependencies
    options:
      roots: ["backend/[as]*/**/*.mts", backend/api]
      excludeRoots: [backend/**/*.test.mts]
      forbiddenFiles: ["tests/[ab].mts"]
      exceptions:
        - roots: [ci/check-*.mts]
          allowedFiles: ["tests/[ab].mts"]
"#,
    )
    .unwrap();
    let refs = super::paths::references(&config, false);
    assert_eq!(refs.len(), 6);
    for reference in &refs {
        let expected = if reference.field.ends_with("allowedFiles[0]")
            || reference.field.ends_with("forbiddenFiles[0]") {
            super::paths::Kind::Glob
        } else if reference.value == "backend/api" {
            super::paths::Kind::Directory
        } else {
            super::paths::Kind::Selector
        };
        assert!(reference.kind == expected, "{}", reference.field);
    }
    assert_eq!(refs[4].field, "rules[0].options.exceptions[0].roots[0]");
    assert_eq!(
        refs[5].field,
        "rules[0].options.exceptions[0].allowedFiles[0]"
    );
}

#[test]
fn markdown_reachability_collects_exclude_root_globs() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: markdown-reachability
    options:
      baselineFile: docs/baseline.json
      excludeRoots: ["docs/**", "guides/*.md"]
"#,
    )
    .unwrap();
    let refs = super::paths::references(&config, false);
    assert_eq!(refs.len(), 3);
    assert_eq!(refs[0].field, "rules[0].options.baselineFile[0]");
    assert!(refs[0].kind == super::paths::Kind::File);
    assert_eq!(refs[1].field, "rules[0].options.excludeRoots[0]");
    assert!(refs[1].kind == super::paths::Kind::Glob);
    assert_eq!(refs[1].value, "docs/**");
    assert_eq!(refs[2].field, "rules[0].options.excludeRoots[1]");
    assert_eq!(refs[2].value, "guides/*.md");
}

#[test]
fn exact_version_manifest_paths_are_literal_and_normalized() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: package-json-no-exact-versions
    options:
      allowedPackages:
        - manifest: packages/app/../app/package.json
          packages: [aa-platform]
        - manifest: "!fixtures/package.json"
          packages: [bb-platform]
"#,
    )
    .unwrap();
    let refs = super::paths::references(&config, false);
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].value, "packages/app/package.json");
    assert_eq!(refs[1].value, "!fixtures/package.json");
    assert!(refs.iter().all(|reference| reference.kind == super::paths::Kind::File));
}

#[test]
fn container_image_paths_collect_only_explicit_dockerfile_globs() {
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: container-image-policy
    options:
      allowedRegistries: [ghcr.io]
      dockerfileGlobs: ["src/**/Dockerfile", "docker/*.Dockerfile",
        "Dockerfile ", "!missing/**/Dockerfile"]
  - rule: container-image-policy
    options:
      allowedRegistries: [ghcr.io]
      dockerfileGlobs: []
  - rule: container-image-policy
    options:
      allowedRegistries: [ghcr.io]
      dockerfileGlobs: false
  - rule: container-image-policy
    options:
      allowedRegistries: [ghcr.io]
"#,
    )
    .unwrap();
    let refs = super::paths::references(&config, false);
    assert_eq!(refs.len(), 4);
    assert_eq!(refs[0].field, "rules[0].options.dockerfileGlobs[0]");
    assert!(refs[0].kind == super::paths::Kind::RepositoryFileGlob);
    assert_eq!(refs[0].value, "src/**/Dockerfile");
    assert_eq!(refs[1].field, "rules[0].options.dockerfileGlobs[1]");
    assert!(refs[1].kind == super::paths::Kind::RepositoryFileGlob);
    assert_eq!(refs[1].value, "docker/*.Dockerfile");
    assert_eq!(refs[2].field, "rules[0].options.dockerfileGlobs[2]");
    assert_eq!(refs[2].value, "Dockerfile ");
    assert_eq!(refs[3].field, "rules[0].options.dockerfileGlobs[3]");
    assert_eq!(refs[3].value, "!missing/**/Dockerfile");
}

#[test]
fn custom_yaml_tagged_stale_paths_are_collected_and_reported() {
    let root = fixture("pass");
    let config = enable(
        serde_yaml::from_str(
            r#"
rules:
  - rule: forbidden-dependencies
    options:
      roots: !custom missing-dir
      excludeRoots: !list [!custom missing-dir/**]
"#,
        )
        .unwrap(),
    );
    let refs = super::paths::references(&config, false);
    assert_eq!(refs.len(), 2);
    assert_eq!(refs[0].field, "rules[1].options.roots[0]");
    assert_eq!(refs[0].value, "missing-dir");
    assert_eq!(refs[1].field, "rules[1].options.excludeRoots[0]");
    assert_eq!(refs[1].value, "missing-dir/**");

    let findings = check_with_files(&root, &config, &files(&root)).unwrap();
    let messages: Vec<_> = findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect();
    assert!(
        messages.iter().any(|message| {
            message.contains("rules[1] (forbidden-dependencies).options.roots[0]")
                && message.contains("missing-dir")
        }),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|message| {
            message.contains("rules[1] (forbidden-dependencies).options.excludeRoots[0]")
                && message.contains("missing-dir/**")
        }),
        "{messages:?}"
    );
}
