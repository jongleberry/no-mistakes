use super::classify::classify_non_registry_specifier;
use super::*;
use std::path::PathBuf;

#[test]
fn only_http_urls_that_a_registry_serves_are_registry_tarballs() {
    for url in [
        "https://registry.example.com/pkg/-/pkg-1.0.0.tgz",
        "HTTP://registry.example.com/@acme/pkg/-/pkg-1.0.0.tgz",
        "https://npm.pkg.github.com/download/@acme/pkg/1.0.0/abc",
    ] {
        assert!(is_registry_tarball_url(url), "{url}");
    }
    for reference in [
        "https://example.com/pkg-1.0.0.tgz",
        "https://codeload.github.com/acme/pkg/tar.gz/abc",
        "file:../vendor/pkg.tgz",
        "vendor/pkg/-/pkg-1.0.0.tgz",
        "",
    ] {
        assert!(!is_registry_tarball_url(reference), "{reference}");
    }
}

fn repo_file(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()))
}

#[test]
fn resolves_formats_and_rejects_binary_or_unknown() {
    assert_eq!(
        resolve_js_lockfile_format(Some("pnpm-lock.yaml"), None),
        Ok(JsLockfileFormat::Pnpm)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("package-lock.json"), None),
        Ok(JsLockfileFormat::Npm)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("npm-shrinkwrap.json"), None),
        Ok(JsLockfileFormat::Npm)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("yarn.lock"), None),
        Ok(JsLockfileFormat::Yarn)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("bun.lock"), None),
        Ok(JsLockfileFormat::Bun)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("bun.lockb"), None),
        Err(FormatResolutionError::BinaryBunLock)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("bun.lockb"), Some(JsLockfileFormat::Bun)),
        Err(FormatResolutionError::BinaryBunLock)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("custom.lock"), Some(JsLockfileFormat::Bun)),
        Ok(JsLockfileFormat::Bun)
    );
    assert_eq!(
        resolve_js_lockfile_format(Some("Cargo.lock"), None),
        Err(FormatResolutionError::Unsupported("Cargo.lock".to_owned()))
    );
    assert_eq!(JsLockfileFormat::Npm.label(), "npm");
    assert_eq!(JsLockfileFormat::Pnpm.label(), "pnpm");
    assert_eq!(JsLockfileFormat::Yarn.label(), "yarn");
    assert_eq!(JsLockfileFormat::Bun.label(), "bun");
}

#[test]
fn classifies_registry_and_non_registry_specifiers() {
    assert_eq!(classify_non_registry_specifier("1.2.3"), None);
    assert_eq!(classify_non_registry_specifier("npm:pkg@1.0.0"), None);
    assert_eq!(classify_non_registry_specifier("workspace:*"), None);
    assert_eq!(classify_non_registry_specifier("root:."), None);
    assert_eq!(
        classify_non_registry_specifier("virtual:abc#npm:^1.0.0"),
        None
    );
    assert_eq!(
        classify_non_registry_specifier("patch:pkg@npm%3A1.0.0#./p.patch"),
        Some("patch")
    );
    assert_eq!(
        classify_non_registry_specifier("https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz"),
        None
    );
    assert_eq!(
        classify_non_registry_specifier("https://registry.npmjs.org/@acme/pkg/-/pkg-1.0.0.tgz"),
        None
    );
    assert_eq!(
        classify_non_registry_specifier(
            "https://registry.example.com/api/npm/npm-virtual/@acme/pkg/-/@acme/pkg-1.0.0.tgz"
        ),
        None
    );
    assert_eq!(
        classify_non_registry_specifier(
            "https://registry.example.com/api/npm/npm-virtual/%40acme/pkg/-/%40acme/pkg-1.0.0.tgz"
        ),
        None
    );
    assert_eq!(
        classify_non_registry_specifier(
            "https://gitlab.example.com/acme/repo/-/releases/v1.0.0.tgz"
        ),
        Some("tarball")
    );
    assert_eq!(
        classify_non_registry_specifier(
            "https://registry.example.com/@acme/pkg/-/@acme/sub/pkg-1.0.0.tgz"
        ),
        Some("tarball")
    );
    assert_eq!(
        classify_non_registry_specifier("https://registry.example.com/pkg/-/not-a-tarball.zip"),
        Some("tarball")
    );
    assert_eq!(
        classify_non_registry_specifier("https://registry.example.com/@acme/pkg/-/@/pkg-1.0.0.tgz"),
        Some("tarball")
    );
    assert_eq!(
        classify_non_registry_specifier("https://npm.pkg.github.com/download/@acme/pkg/1.0.0/abc"),
        None
    );
    assert_eq!(
        classify_non_registry_specifier("https://example.com/pkg.tgz"),
        Some("tarball")
    );
    assert_eq!(
        classify_non_registry_specifier("https://example.com/acme/repo.git#commit=abc"),
        Some("git")
    );
    assert_eq!(
        classify_non_registry_specifier("github:acme/repo"),
        Some("git")
    );
    assert_eq!(
        classify_non_registry_specifier("file:../vendor/pkg"),
        Some("directory")
    );
    assert_eq!(
        classify_non_registry_specifier("file:../vendor/pkg.tgz"),
        Some("tarball")
    );
    assert_eq!(
        classify_non_registry_specifier("portal:../vendor/pkg"),
        Some("portal")
    );
    assert_eq!(
        classify_non_registry_specifier("link:../vendor/pkg"),
        Some("link")
    );
    assert_eq!(
        classify_non_registry_specifier("custom:opaque"),
        Some("other")
    );
}

#[test]
fn npm_registry_and_importer_adapters_parse_saved_fixtures() {
    let pass =
        repo_file("test-cases/rules/package-json-registry-only/fixture/npm-pass/package-lock.json");
    let findings = check_npm_registry_resolutions(&pass, &[], |globs| {
        let globs = globs.to_vec();
        move |candidate: &str| {
            globs.iter().any(|g| {
                g.strip_suffix("/*")
                    .is_some_and(|p| candidate.starts_with(p))
            })
        }
    })
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");

    let scoped_pass = repo_file(
        "test-cases/rules/package-json-registry-only/fixture/npm-scoped-registry-pass/package-lock.json",
    );
    let scoped_findings = check_npm_registry_resolutions(&scoped_pass, &[], |_| |_| false).unwrap();
    assert!(scoped_findings.is_empty(), "{scoped_findings:?}");

    let fail =
        repo_file("test-cases/rules/package-json-registry-only/fixture/npm-fail/package-lock.json");
    let findings = check_npm_registry_resolutions(&fail, &[], |_| |_| false).unwrap();
    assert_eq!(findings.len(), 5, "{findings:?}");

    let unresolvable = repo_file(
        "test-cases/rules/package-json-registry-only/fixture/npm-unresolvable-link/package-lock.json",
    );
    let err = check_npm_registry_resolutions(&unresolvable, &[], |_| |_| false).unwrap_err();
    assert!(err.contains("unresolvable link"), "{err}");
    assert!(err.contains("node_modules/broken-link"), "{err}");

    let v1 = repo_file(
        "test-cases/rules/package-json-registry-only/fixture/npm-v1-fail/package-lock.json",
    );
    let v1_findings = check_npm_registry_resolutions(&v1, &[], |_| |_| false).unwrap();
    assert_eq!(v1_findings.len(), 2, "{v1_findings:?}");
    assert!(matches!(
        parse_npm_importers(&v1),
        Err(ImporterParseError::UnsupportedVersion(_))
    ));

    let ws = repo_file(
        "test-cases/rules/forbidden-workspace-closure/npm-transitive-fail/package-lock.json",
    );
    let importers = parse_npm_importers(&ws).unwrap();
    assert!(importers.contains_key("packages/app"));
    let domain = &importers["packages/domain"];
    assert_eq!(
        domain.dependencies[0].resolution_name.as_deref(),
        Some("@acme/secret")
    );
    assert_eq!(
        npm_alias_target("npm:@acme/secret@^1.0.0").as_deref(),
        Some("@acme/secret")
    );
    assert_eq!(
        npm_alias_target("npm:left-pad@1.3.0").as_deref(),
        Some("left-pad")
    );
}

#[test]
fn yarn_and_bun_adapters_parse_saved_fixtures_and_reject_invalid() {
    let yarn_pass =
        repo_file("test-cases/rules/package-json-registry-only/fixture/yarn-berry-pass/yarn.lock");
    assert!(check_yarn_registry_resolutions(&yarn_pass)
        .unwrap()
        .is_empty());

    let yarn_fail =
        repo_file("test-cases/rules/package-json-registry-only/fixture/yarn-berry-fail/yarn.lock");
    assert_eq!(
        check_yarn_registry_resolutions(&yarn_fail).unwrap().len(),
        6
    );

    let classic_pass = repo_file(
        "test-cases/rules/package-json-registry-only/fixture/yarn-classic-pass/yarn.lock",
    );
    assert!(check_yarn_registry_resolutions(&classic_pass)
        .unwrap()
        .is_empty());
    assert!(matches!(
        parse_yarn_importers(&classic_pass),
        Err(ImporterParseError::UnsupportedVersion(_))
    ));

    let classic_fail = repo_file(
        "test-cases/rules/package-json-registry-only/fixture/yarn-classic-fail/yarn.lock",
    );
    assert_eq!(
        check_yarn_registry_resolutions(&classic_fail)
            .unwrap()
            .len(),
        2
    );

    let yarn_ws = repo_file(
        "test-cases/rules/forbidden-workspace-closure/yarn-berry-transitive-fail/yarn.lock",
    );
    let yarn_importers = parse_yarn_importers(&yarn_ws).unwrap();
    assert!(yarn_importers["packages/domain"].merged_manifest_fields);
    assert_eq!(
        yarn_importers["packages/domain"].dependencies[0]
            .resolution_name
            .as_deref(),
        Some("@acme/secret")
    );

    let yarn_malformed_deps =
        repo_file("test-cases/rules/forbidden-workspace-closure/yarn-malformed-deps/yarn.lock");
    assert!(matches!(
        parse_yarn_importers(&yarn_malformed_deps),
        Err(ImporterParseError::Malformed(msg)) if msg.contains("dependencies.@acme/secret")
    ));

    let bun_pass =
        repo_file("test-cases/rules/package-json-registry-only/fixture/bun-pass/bun.lock");
    assert!(check_bun_registry_resolutions(&bun_pass)
        .unwrap()
        .is_empty());
    let bun_fail =
        repo_file("test-cases/rules/package-json-registry-only/fixture/bun-fail/bun.lock");
    assert_eq!(check_bun_registry_resolutions(&bun_fail).unwrap().len(), 5);
    let bun_bad =
        repo_file("test-cases/rules/package-json-registry-only/fixture/bun-malformed/bun.lock");
    assert!(check_bun_registry_resolutions(&bun_bad).is_err());
    for (check, rel) in [
        ("bun", "bun-unrecognized-specifier/bun.lock"),
        ("yarn", "yarn-berry-unrecognized/yarn.lock"),
        ("yarn", "yarn-classic-unrecognized/yarn.lock"),
        ("npm", "npm-unrecognized-resolved/package-lock.json"),
    ] {
        let content = repo_file(&format!(
            "test-cases/rules/package-json-registry-only/fixture/{rel}"
        ));
        let result = match check {
            "bun" => check_bun_registry_resolutions(&content),
            "yarn" => check_yarn_registry_resolutions(&content),
            _ => check_npm_registry_resolutions(&content, &[], |_| |_| false),
        };
        assert!(result.unwrap_err().contains("unrecognized"), "{rel}");
    }

    let bun_ws =
        repo_file("test-cases/rules/forbidden-workspace-closure/bun-transitive-fail/bun.lock");
    let bun_importers = parse_bun_importers(&bun_ws).unwrap();
    assert_eq!(
        bun_importers["packages/app"].dependencies[0]
            .resolved_workspace_path
            .as_deref(),
        Some("packages/domain")
    );
    let bun_no_ws =
        repo_file("test-cases/rules/forbidden-workspace-closure/bun-missing-workspaces/bun.lock");
    assert!(matches!(
        parse_bun_importers(&bun_no_ws),
        Err(ImporterParseError::NoImporters(_))
    ));
}

#[test]
fn policy_adapters_reject_malformed_shapes() {
    for bad in [
        "{}",
        r#"{"lockfileVersion":9}"#,
        r#"{"lockfileVersion":1,"dependencies":"bad"}"#,
        r#"{"lockfileVersion":1,"dependencies":{"a":1}}"#,
        r#"{"lockfileVersion":1,"dependencies":{"a":{"version":1}}}"#,
        r#"{"lockfileVersion":1,"dependencies":{"a":{"version":"1.0.0","resolved":1}}}"#,
        r#"{"lockfileVersion":1,"dependencies":{"a":{"dependencies":1}}}"#,
        r#"{"lockfileVersion":3}"#,
        r#"{"lockfileVersion":3,"packages":{"a":1}}"#,
        r#"{"lockfileVersion":3,"packages":{"node_modules/a":{"link":true}}}"#,
        r#"{"lockfileVersion":3,"packages":{"node_modules/a":{"link":true,"resolved":123}}}"#,
        r#"{"lockfileVersion":3,"packages":{"node_modules/a":{"link":true,"resolved":"   "}}}"#,
        r#"{"lockfileVersion":3,"packages":{"node_modules/a":{"resolved":123,"integrity":"sha512-x"}}}"#,
        r#"{"lockfileVersion":3,"packages":{"node_modules/a":{"resolved":" ","integrity":"sha512-x"}}}"#,
    ] {
        assert!(
            check_npm_registry_resolutions(bad, &[], |_| |_| false).is_err(),
            "{bad}"
        );
    }
    let npm_non_ws = check_npm_registry_resolutions(
        r#"{"lockfileVersion":3,"packages":{"vendor/pkg":{"name":"p","version":"1.0.0"},"vendor/g":{"name":"g","resolved":"git+https://example.com/g.git"}}}"#,
        &[],
        |_| |_| false,
    )
    .unwrap();
    assert_eq!(npm_non_ws.len(), 2);

    for bad in [
        "{}",
        r#"{"lockfileVersion":9}"#,
        r#"{"lockfileVersion":3}"#,
        r#"{"lockfileVersion":3,"packages":{"a":1}}"#,
        r#"{"lockfileVersion":3,"packages":{"":{"dependencies":1}}}"#,
        r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"a":1}}}}"#,
        r#"{"lockfileVersion":3,"packages":{"node_modules/a":{}}}"#,
        r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/a":1}}"#,
        r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/a":{"link":true}}}"#,
    ] {
        assert!(parse_npm_importers(bad).is_err(), "{bad}");
    }

    for bad in [
        "__metadata: 1",
        "__metadata: {}\nfoo: 1",
        "foo: {}\n",
        "__metadata: {}\n1: {}\n",
        "__metadata: {}\n'foo@npm:1.0.0':\n  resolution: 123\n",
    ] {
        assert!(check_yarn_registry_resolutions(bad).is_err(), "{bad}");
        assert!(parse_yarn_importers(bad).is_err(), "{bad}");
    }
    assert!(check_yarn_registry_resolutions(
        "__metadata: {}\n'foo@npm:1.0.0':\n  resolution: ''\n"
    )
    .is_err());
    for bad in [
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependencies: 1\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependencies:\n    1: '1.0.0'\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependencies:\n    a: 1\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  peerDependencies: []\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  peerDependencies:\n    a: 1\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependenciesMeta: 1\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependenciesMeta:\n    1: {}\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependenciesMeta:\n    a: 1\n",
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependenciesMeta:\n    a:\n      optional: 'yes'\n",
    ] {
        assert!(
            matches!(parse_yarn_importers(bad), Err(ImporterParseError::Malformed(_))),
            "{bad}"
        );
    }
    assert!(parse_yarn_importers("- item").is_err());
    assert!(parse_yarn_importers("not: yarn: [").is_err());
    assert!(matches!(
        parse_yarn_importers("__metadata: {}\nfoo:\n  resolution: 'foo@npm:1.0.0'\n"),
        Err(ImporterParseError::NoImporters(_))
    ));
    let yarn_opt = parse_yarn_importers(
        "__metadata: {}\n'app@workspace:.':\n  resolution: 'app@workspace:.'\n  dependencies:\n    opt-lib: '1.0.0'\n  dependenciesMeta:\n    opt-lib:\n      optional: true\n  peerDependencies:\n    peer-lib: '1.0.0'\n",
    )
    .unwrap();
    assert_eq!(yarn_opt["."].optional_dependencies.len(), 1);
    assert_eq!(yarn_opt["."].peer_dependencies.as_ref().unwrap().len(), 1);

    for bad in [
        "{",
        r#"{"overrides":1,"packages":{}}"#,
        r#"{"workspaces":1,"packages":{}}"#,
        r#"{"packages":{"a":1}}"#,
        r#"{"packages":{"a":[]}}"#,
    ] {
        assert!(check_bun_registry_resolutions(bad).is_err(), "{bad}");
    }
    for bad in [
        "{",
        "[]",
        r#"{"workspaces":{},"packages":1}"#,
        r#"{"workspaces":{"":{}},"packages":{"a":1}}"#,
        r#"{"workspaces":{"":{}},"packages":{"a":[]}}"#,
        r#"{"workspaces":{"":1}}"#,
        r#"{"workspaces":{}}"#,
    ] {
        assert!(parse_bun_importers(bad).is_err(), "{bad}");
    }
    assert!(check_npm_registry_resolutions(
        r#"{"lockfileVersion":3,"packages":{"":{"workspaces":{"packages":["pkgs/*"]}},"pkgs/a":{"name":"a"}}}"#,
        &[],
        |globs| {
            let globs = globs.to_vec();
            move |c: &str| globs.iter().any(|g| c.starts_with(g.trim_end_matches("/*")))
        },
    )
    .unwrap()
    .is_empty());
    assert_eq!(
        classify_non_registry_specifier("https://invalid url"),
        Some("tarball")
    );
}
