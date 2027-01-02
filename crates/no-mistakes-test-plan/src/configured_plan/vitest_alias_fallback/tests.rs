use super::*;
use no_mistakes_core::codebase::test_discovery::TestExecutionTarget;
use no_mistakes_testing_engine::vitest_project_merge::UnreadVitestAlias;

fn base_project(config: Option<&str>, project_name: Option<&str>) -> ConfigProject {
    ConfigProject {
        config: config.map(str::to_string),
        runner_project_arg: project_name.map(str::to_string),
        policy_name: project_name.map(str::to_string),
        include: vec!["**/*.test.ts".to_string()],
        unread_vitest_aliases: vec![UnreadVitestAlias {
            path: PathBuf::from("/repo/vitest.config.ts"),
            line: 7,
            offset: 0,
            field: "resolve.alias",
        }],
        ..ConfigProject::default()
    }
}

fn target(config: Option<&str>, project: Option<&str>) -> TestExecutionTarget {
    TestExecutionTarget {
        cwd: None,
        runner: "vitest".to_string(),
        config: config.map(str::to_string),
        workspace: false,
        project: project.map(str::to_string),
        base_command: Vec::new(),
        runner_args: Vec::new(),
    }
}

#[test]
fn vite_aliasable_module_filters_non_module_and_config_files() {
    for path in [
        "mocks/card.tsx",
        "src/helper.ts",
        "src/helper.mjs",
        "src/styles.css",
        "src/theme.SCSS",
        "src/theme.sass",
        "src/theme.less",
        "src/reset.styl",
        "src/reset.stylus",
        "src/reset.pcss",
        "src/reset.sss",
        "src/widget.vue",
        "src/widget.svelte",
        "src/icon.svg",
        "src/image.png",
        "src/photo.jpg",
        "src/photo.jpeg",
        "src/photo.jfif",
        "src/photo.pjpeg",
        "src/photo.pjp",
        "src/image.apng",
        "src/image.bmp",
        "src/image.gif",
        "src/image.ico",
        "src/image.webp",
        "src/image.avif",
        "src/image.cur",
        "src/image.jxl",
        "src/video.mp4",
        "src/video.webm",
        "src/audio.ogg",
        "src/audio.mp3",
        "src/audio.wav",
        "src/audio.flac",
        "src/audio.aac",
        "src/audio.opus",
        "src/video.mov",
        "src/audio.m4a",
        "src/captions.vtt",
        "src/font.woff",
        "src/font.woff2",
        "src/font.eot",
        "src/font.ttf",
        "src/font.otf",
        "src/manifest.webmanifest",
        "src/document.pdf",
        "src/data.txt",
        "src/module.wasm",
        "src/data.json",
    ] {
        assert!(
            is_vite_aliasable_module(Path::new(path)),
            "expected aliasable: {path}"
        );
    }
    for path in [
        "README.md",
        "docs/page.mdx",
        "vitest.yml",
        "config.yaml",
        "config.toml",
        "config.xml",
        "data.csv",
        "schema.graphql",
        "query.sql",
        "Cargo.toml",
        "src/main.rs",
        "src/types.d.ts",
        "package.json",
        "package-lock.json",
        "tsconfig.json",
        "tsconfig.app.json",
        "jsconfig.json",
    ] {
        assert!(
            !is_vite_aliasable_module(Path::new(path)),
            "expected non-aliasable: {path}"
        );
    }
}

#[test]
fn unnamed_project_matches_only_its_own_config_targets() {
    let root = Path::new("/repo");
    let own = root.join("own.test.ts");
    let other = root.join("other.test.ts");
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![own.clone(), other.clone()];
    discovered.targets_by_path = BTreeMap::from([
        (
            own.clone(),
            vec![
                target(Some("vitest.a.config.ts"), None),
                target(Some("vitest.b.config.ts"), None),
            ],
        ),
        (other, vec![target(Some("vitest.b.config.ts"), None)]),
    ]);
    let mut proj = base_project(Some("vitest.a.config.ts"), None);
    proj.scope = Some(".".to_string());
    let fallback = selection(
        root,
        &[root.join("mocks/stub.ts")],
        &[],
        Some(&[proj]),
        &discovered,
        None,
        std::iter::empty(),
    )
    .expect("expected fallback");
    assert_eq!(fallback.candidates.len(), 1);
    assert_eq!(fallback.candidates[0].test_file, "own.test.ts");
    assert_eq!(fallback.candidates[0].targets.len(), 1);
    assert_eq!(
        fallback.candidates[0].targets[0].config.as_deref(),
        Some("vitest.a.config.ts")
    );
}

#[test]
fn unknown_owner_falls_back_to_all_discovered_tests() {
    let root = Path::new("/repo");
    let a = root.join("a.test.ts");
    let b = root.join("b.test.ts");
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![a.clone(), b.clone()];
    discovered.targets_by_path =
        BTreeMap::from([(a, vec![target(None, None)]), (b, vec![target(None, None)])]);
    let proj = base_project(None, None);
    let fallback = selection(
        root,
        &[root.join("mocks/stub.ts")],
        &[],
        Some(&[proj]),
        &discovered,
        None,
        std::iter::empty(),
    )
    .expect("expected framework fallback");
    assert!(fallback.reason.contains("discovered Vitest tests"));
    assert_eq!(fallback.candidates.len(), 2);
}

#[test]
fn warning_message_includes_file_line_and_rewrite_advice() {
    let root = Path::new("/repo");
    let list = warnings(
        root,
        Some(&[base_project(Some("vitest.config.ts"), Some("a"))]),
    );
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].r#type, "test-config-fallback");
    assert_eq!(list[0].file, "vitest.config.ts");
    assert_eq!(list[0].line, Some(7));
    assert!(list[0]
        .message
        .contains("Cannot resolve 1 Vitest `resolve.alias` entry statically."));
    assert!(list[0].message.contains("fileURLToPath(new URL(...))"));
}

#[test]
fn warnings_group_per_file_and_field_and_deduplicate_same_offset() {
    let root = Path::new("/repo");
    let mut a = base_project(Some("vitest.config.ts"), Some("a"));
    a.unread_vitest_aliases = vec![
        UnreadVitestAlias {
            path: PathBuf::from("/repo/vitest.config.ts"),
            line: 12,
            offset: 120,
            field: "resolve.alias",
        },
        UnreadVitestAlias {
            path: PathBuf::from("/repo/vitest.config.ts"),
            line: 12,
            offset: 145,
            field: "resolve.alias",
        },
        UnreadVitestAlias {
            path: PathBuf::from("/repo/vitest.config.ts"),
            line: 20,
            offset: 260,
            field: "resolve.alias",
        },
        UnreadVitestAlias {
            path: PathBuf::from("/repo/vitest.config.ts"),
            line: 5,
            offset: 40,
            field: "resolve",
        },
    ];
    let mut b = base_project(Some("vitest.config.ts"), Some("b"));
    b.unread_vitest_aliases = vec![
        UnreadVitestAlias {
            path: PathBuf::from("/repo/vitest.config.ts"),
            line: 12,
            offset: 120,
            field: "resolve.alias",
        },
        UnreadVitestAlias {
            path: PathBuf::from("/repo/other.config.ts"),
            line: 9,
            offset: 80,
            field: "test.alias",
        },
    ];
    let list = warnings(root, Some(&[a, b]));
    assert_eq!(list.len(), 3);
    assert_eq!(list[0].file, "other.config.ts");
    assert_eq!(list[0].line, Some(9));
    assert!(list[0]
        .message
        .contains("Cannot resolve 1 Vitest `test.alias` entry statically."));
    assert_eq!(list[1].file, "vitest.config.ts");
    assert_eq!(list[1].line, Some(5));
    assert!(list[1]
        .message
        .contains("Cannot resolve 1 Vitest `resolve` entry statically."));
    assert_eq!(list[2].file, "vitest.config.ts");
    assert_eq!(list[2].line, Some(12));
    assert!(list[2]
        .message
        .contains("Cannot resolve 3 Vitest `resolve.alias` entries statically."));
}

#[test]
fn test_filter_skips_test_files_from_unreached_candidates() {
    let root = Path::new("/repo");
    let a = root.join("a.test.ts");
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![a.clone()];
    discovered.targets_by_path = BTreeMap::from([(a, vec![target(None, None)])]);
    let proj = base_project(None, None);
    let filter = TestFileFilter::fallback_only();
    let fallback = selection(
        root,
        &[root.join("e2e/checkout.spec.ts")],
        &[],
        Some(&[proj]),
        &discovered,
        Some(&filter),
        std::iter::empty(),
    );
    assert!(fallback.is_none());
}

#[test]
fn symbol_qualified_reason_counts_as_reached_normally() {
    let root = Path::new("/repo");
    let a = root.join("a.test.ts");
    let mut discovered = DiscoveredTests::default();
    discovered.tests = vec![a.clone()];
    discovered.targets_by_path = BTreeMap::from([(a, vec![target(None, None)])]);
    let proj = base_project(None, None);
    let selected = SelectedTest {
        kind: None,
        native_scope: Default::default(),
        test_file: "a.test.ts".to_string(),
        confidence: Confidence::High,
        reasons: vec![ImpactReason::new(
            "src/helper.ts#myHelper".to_string(),
            vec!["src/helper.ts".to_string(), "a.test.ts".to_string()],
            vec!["dependency".to_string()],
            vec![None],
        )],
        targets: Vec::new(),
    };
    let fallback = selection(
        root,
        &[root.join("src/helper.ts")],
        &[],
        Some(&[proj]),
        &discovered,
        None,
        std::iter::once(&selected),
    );
    assert!(fallback.is_none());
}
