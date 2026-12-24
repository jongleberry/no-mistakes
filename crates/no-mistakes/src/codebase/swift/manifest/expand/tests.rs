use super::expand_manifest;
use crate::codebase::swift::manifest::test_support::parse_manifest_targets;
use crate::swift_api;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const CONSTANTS: &str = "swift-manifest-constant-names/fixture";
const HELPERS: &str = "swift-manifest-target-helpers/fixture";
const LITERAL: &str = "swift-manifest-target-helpers/literal";
const UNREAD: &str = "swift-manifest-target-helpers/unread";
const QUIET: &str = "swift-manifest-target-helpers/quiet";
const BLOCKS: &str = "swift-manifest-target-helpers/blocks";
const CHOICES: &str = "swift-manifest-target-helpers/choices";
const CONDITIONS: &str = "swift-manifest-target-helpers/conditions";
const REFERENCES: &str = "swift-manifest-target-helpers/references";
const DEPENDENCIES: &str = "swift-manifest-target-helpers/dependency-lists";
const GROUPS: &str = "swift-manifest-target-helpers/groups";
const GROUPS_LITERAL: &str = "swift-manifest-target-helpers/groups-literal";
const UNREAD_TYPES: &str = "swift-manifest-target-helpers/unread-types";

fn root(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(case)
}

fn manifest(case: &str) -> String {
    std::fs::read_to_string(root(case).join("Package.swift")).expect("read manifest")
}

fn assert_test_targets(case: &str, cases: &[(&str, &[&str])]) {
    let report = swift_api::analyze_project(&root(case), None).expect("analyze package");
    for (changed, expected) in cases {
        let targets = report.test_targets(changed);
        let names: Vec<_> = targets.iter().map(|row| row.target.as_str()).collect();
        assert_eq!(names, *expected, "{changed}");
    }
}

/// Lines of the manifest that have a gap, with the source text of each.
fn gap_lines(source: &str) -> Vec<(u32, &str)> {
    let gaps = expand_manifest(source).gaps.into_iter();
    gaps.map(|gap| {
        let line = source.lines().nth(gap.line as usize - 1).expect("a line");
        (gap.line, line.trim())
    })
    .collect()
}

#[test]
fn targets_named_by_constants_are_covered() {
    let profile = "FeatureProfileTests";
    assert_test_targets(
        CONSTANTS,
        &[
            (
                "Sources/Core/Core.swift",
                &["CoreTests", profile, "LoginTests"],
            ),
            ("Sources/Login/LoginForm.swift", &["LoginTests"]),
            ("Sources/FeatureProfile/ProfileCard.swift", &[profile]),
        ],
    );
}

#[test]
fn only_certain_and_complete_values_are_expanded() {
    let source = manifest(CONSTANTS);
    let expanded = expand_manifest(&source).text;
    for text in [
        r#".library(name: "Login", targets: ["Login"])"#,
        r#".testTarget(name: "LoginTests", dependencies: [.byName(name: "Login")])"#,
        r#".target(name: "FeatureProfile", dependencies: ["Core"])"#,
        r#".testTarget(name: "FeatureProfileTests", dependencies: [.target(name: "FeatureProfile")])"#,
        r#".target(name: "Reports", "#,
        r#".target(name: "Wishlist", "#,
        r#".target(name: "Cart", dependencies: ["Core"])"#,
        // Kept: a `var`, a name with two values, a part of a longer expression,
        // a local name that hides the constant, a path, and a text that is too
        // long for a name.
        ".target(name: search, ",
        ".target(name: storage, ",
        ".target(name: login.uppercased(), ",
        ".target(name: prefix - login, ",
        ".target(name: Names.cart, ",
        "path: login)",
        ".append(.target(name: login))",
        ".target(name: wider, ",
        ".target(name: widest, ",
    ] {
        assert!(expanded.contains(text), "{text} not in {expanded}");
    }
    assert!(matches!(expand_manifest(&expanded).text, Cow::Borrowed(_)));
}

#[test]
fn names_that_stay_unread_are_reported() {
    let source = manifest(CONSTANTS);
    let dependencies = r#", dependencies: ["Core"]),"#;
    let expected: Vec<String> = [
        "extra.append(.target(name: login))".to_string(),
        format!(".target(name: search{dependencies}"),
        format!(".target(name: storage{dependencies}"),
        format!(".target(name: login.uppercased(){dependencies}"),
        format!(".target(name: Names.cart{dependencies}"),
        format!(".target(name: prefix - login{dependencies}"),
        format!(".target(name: wider{dependencies}"),
        format!(".target(name: widest{dependencies}"),
    ]
    .into();
    let lines: Vec<_> = gap_lines(&source)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(lines, expected);
}

#[test]
fn helper_targets_equal_the_same_targets_written_out() {
    let targets = |source: &str| {
        let mut targets = parse_manifest_targets(source);
        targets.sort_by(|a, b| a.name.cmp(&b.name));
        targets
            .into_iter()
            .map(|target| {
                let packages = target.product_packages;
                let kind = (target.is_test, target.guessed_root);
                (
                    target.name,
                    kind,
                    target.dependencies,
                    packages,
                    target.roots,
                )
            })
            .collect::<Vec<_>>()
    };
    for (helpers, literal) in [(HELPERS, LITERAL), (GROUPS, GROUPS_LITERAL)] {
        let helpers = manifest(helpers);
        let expanded = expand_manifest(&helpers);
        assert_eq!(expanded.gaps, []);
        let literal = manifest(literal);
        assert_eq!(targets(&expanded.text), targets(&literal));
        assert_eq!(expand_manifest(&literal).gaps, []);
    }
}

#[test]
fn a_condition_in_a_helper_keeps_the_dependencies_around_it() {
    assert_test_targets(
        GROUPS,
        &[
            (
                "Sources/Core/CorePrice.swift",
                &["AppTests", "CardTests", "DefaultTests", "SuiteTests"],
            ),
            (
                "Sources/Crypto/CryptoPrice.swift",
                &["AppTests", "CardTests", "SuiteAppleTests"],
            ),
            (
                "Sources/Shim/ShimPrice.swift",
                &["AppTests", "CardTests", "DefaultTests", "SuiteLinuxTests"],
            ),
        ],
    );
}

#[test]
fn targets_built_by_helpers_are_covered() {
    assert_test_targets(
        HELPERS,
        &[
            (
                "Sources/Core/Core.swift",
                &["CartScreenTests", "CartTests", "CoreTests", "LoginTests"],
            ),
            (
                "Sources/Login/LoginForm.swift",
                &["CartScreenTests", "CartTests", "LoginTests"],
            ),
            ("Sources/Cart/Cart.swift", &["CartScreenTests", "CartTests"]),
            ("Sources/CartScreen/CartScreen.swift", &["CartScreenTests"]),
            ("Sources/Icons/Icon.swift", &["ThemeTests"]),
            ("Modules/Theme/Theme.swift", &["ThemeTests"]),
            ("Sources/Profile/ProfileCard.swift", &["ProfileTests"]),
        ],
    );
}

#[test]
fn unread_helper_forms_are_reported_with_their_line() {
    let source = manifest(UNREAD);
    let expected = [
        (50, "package.targets.append(.target(name: name))"),
        (55, ".target(name: name)"),
        (65, "feature(flavor),"),
        (66, r#"feature("Theme", uses: shared),"#),
        (67, r#"feature("Icons", uses: dependencies("Core")),"#),
        (68, r#"feature(name: "Wrong"),"#),
        (69, r#"feature("Settings".lowercased()),"#),
        (70, r#"twice("Twice"),"#),
        (72, ".target(name: flavor),"),
        (73, r#".target(name: "Flavor" + flavor),"#),
        (
            74,
            r#".target(name: "Local", dependencies: [.target(name: flavor)]),"#,
        ),
        (75, "] + looped(names)"),
        (76, "+ mapped(names)"),
        (77, r#"+ many("One", "Two")"#),
        (78, r#"+ endless("Tab")"#),
        (79, "+ names.map { feature($0) }"),
        (80, "+ names.map(feature)"),
        (86, "target.dependencies.append(.target(name: flavor))"),
        (
            90,
            r#"package.targets.append(.testTarget(name: "\(name)Tests"))"#,
        ),
        (94, r#"package.targets[0].dependencies.append("Shim")"#),
        (95, r#"package.targets[0].dependencies += ["Shim"]"#),
    ];
    assert_eq!(gap_lines(&source), expected);
}

#[test]
fn helpers_with_only_literal_targets_are_quiet() {
    assert_eq!(gap_lines(&manifest(QUIET)), []);
    let covering = [
        "AllTests",
        "AppleTests",
        "CoreTests",
        "DarwinTests",
        "GateTests",
        "GlibcTests",
        "LintTests",
        "LinuxTests",
        "NightlyTests",
        "RemoteTests",
        "SlowTests",
        "SmokeTests",
        "StageTests",
        "SuiteTests",
        "ToolTests",
    ];
    assert_test_targets(QUIET, &[("Sources/Core/Core.swift", &covering)]);
}

/// Targets the manifest writes as literals are read without the expansion too.
#[test]
fn no_literal_target_is_lost() {
    for case in [
        CONSTANTS,
        HELPERS,
        LITERAL,
        UNREAD,
        QUIET,
        UNREAD_TYPES,
        BLOCKS,
        CHOICES,
        CONDITIONS,
        REFERENCES,
        GROUPS,
    ] {
        let source = manifest(case);
        let names = |text: &str| -> BTreeSet<String> {
            let targets = parse_manifest_targets(text).into_iter();
            targets.map(|target| target.name).collect()
        };
        let expanded = names(&expand_manifest(&source).text);
        let lost: Vec<_> = names(&source).difference(&expanded).cloned().collect();
        assert_eq!(lost, Vec::<String>::new(), "{case}");
    }
}

#[test]
fn targets_that_only_a_block_uses_are_kept_and_reported() {
    let source = manifest(BLOCKS);
    let lines: Vec<_> = gap_lines(&source)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    let expected = [
        "+ mapped()",
        "+ scoped()",
        "+ looped()",
        r#"+ gated([.testTarget(name: "GatedTests", dependencies: ["Core"])])"#,
        "+ gated(nested())",
    ];
    assert_eq!(lines, expected);
    let covering = [
        "GatedTests",
        "LoopedTests",
        "MappedTests",
        "NestedTests",
        "ScopedTests",
    ];
    assert_test_targets(BLOCKS, &[("Sources/Core/Core.swift", &covering)]);
}

#[test]
fn a_target_with_two_declarations_keeps_what_either_can_add() {
    assert_eq!(gap_lines(&manifest(CHOICES)), []);
    assert_test_targets(
        CHOICES,
        &[
            (
                "Sources/Core/Core.swift",
                &["CheckTests", "CoreTests", "SmokeTests"],
            ),
            ("Sources/Kit/Kit.swift", &["SmokeTests"]),
            (
                "Tests/SmokeTests/Slow/SlowPriceTests.swift",
                &["SmokeTests"],
            ),
            ("Tests/SmokeTests/Data/Sample.swift", &[]),
        ],
    );
}

#[test]
fn both_branches_of_a_conditional_dependency_are_read() {
    assert_eq!(gap_lines(&manifest(CONDITIONS)), []);
    assert_test_targets(
        CONDITIONS,
        &[
            (
                "Sources/Core/Price.swift",
                &["ItemTests", "JoinedTests", "KindTests", "PlainTests"],
            ),
            (
                "Sources/Crypto/Price.swift",
                &["ItemTests", "KindTests", "ListTests"],
            ),
            (
                "Sources/Shim/Price.swift",
                &["ItemTests", "JoinedTests", "KindTests", "ListTests"],
            ),
        ],
    );
}

#[test]
fn a_dependency_constant_does_not_change_its_target() {
    let source = manifest(REFERENCES);
    let gaps = gap_lines(&source);
    let lines: Vec<_> = gaps.iter().map(|(_, text)| *text).collect();
    assert_eq!(
        lines,
        [
            r#"testDependencies.append(.target(name: name + "Mocks"))"#,
            r#"extraDependencies.append(.target(name: name + "Extras"))"#,
            r#"moreDependencies += [.target(name: name + "Samples")]"#,
            r#"feature(edition, uses: [.target(name: "Core")]),"#,
        ]
    );
    assert_test_targets(
        REFERENCES,
        &[
            ("Sources/Core/Prices/Price.swift", &["CoreTests"]),
            ("Sources/Core/Drafts/Price.swift", &[]),
            ("Sources/Core/Notes/Price.swift", &[]),
            ("Sources/Kit/Price.swift", &["KitTests"]),
            ("Sources/Kit/Drafts/Price.swift", &[]),
            ("Sources/Theme/Colors/Price.swift", &["ThemeTests"]),
            ("Sources/Theme/Notes/Price.swift", &[]),
            ("Sources/Mocks/Price.swift", &["MocksTests"]),
        ],
    );
}

#[test]
fn a_literal_target_does_not_hide_an_unread_one() {
    let source = manifest(UNREAD_TYPES);
    let lines: Vec<_> = gap_lines(&source)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    let expected = [
        "let extra: [Target] = names.map { .target(name: $0) }",
        ".target(name: name)",
        r#"let test: (String, [Target.Dependency]) -> Target = { .testTarget(name: $0 + "Tests", dependencies: $1) }"#,
        "let made = { (name: String, uses: [Target.Dependency]) -> Target in .target(name: name, dependencies: uses) }",
        "] + looped()",
        "+ appended()",
        "+ called()",
        "+ passed()",
        "+ mapped()",
        "+ nested()",
        "+ platform()",
        "+ computed()",
        "+ closure()",
        "+ renamed()",
        "+ outside()",
        "+ local()",
        "+ partly(names[0])",
        "+ shadowed()",
        r#"+ hidden("Kit")"#,
    ];
    assert_eq!(lines, expected);
}

#[test]
fn dependency_lists_that_are_not_literal_are_reported() {
    let source = manifest(DEPENDENCIES);
    let gaps = expand_manifest(&source).gaps;
    let start = "Some dependencies of this target cannot be read";
    assert!(gaps.iter().all(|gap| gap.message.starts_with(start)));
    let targets: Vec<_> = gap_lines(&source)
        .into_iter()
        .map(|(_, text)| text.split('"').nth(1).expect("a name"))
        .collect();
    let expected = ["Named", "Joined", "Member", "Called", "Suffix", "Mapped"];
    assert_eq!(targets, expected);
}

#[test]
fn the_tree_belongs_to_the_expanded_text() {
    for case in [HELPERS, LITERAL] {
        let source = manifest(case);
        let expanded = expand_manifest(&source);
        let end = expanded.tree.root_node().end_byte();
        assert_eq!(end, expanded.text.len(), "{case}");
    }
}
