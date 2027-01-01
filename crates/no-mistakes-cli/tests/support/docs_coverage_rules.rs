use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use std::collections::BTreeSet;
use std::path::Path;

use super::{docs_rule_pages, read, repo_root, rule_ids_from_source, rule_inventory};

fn documented_rule_ids(root: &Path) -> BTreeSet<String> {
    let mut ids = rule_ids_from_source(root);
    ids.extend(no_mistakes::codebase::rules::rule_ids::configurable_rule_ids().map(str::to_owned));
    ids
}

fn skill_reference(root: &Path, rule_id: &str) -> String {
    let path = docs_rule_pages::reference_path(root, rule_id);
    assert!(path.exists(), "missing skill reference {}", path.display());
    read(&path)
}

fn has_heading(body: &str, topic: &str) -> bool {
    let mut heading = None;
    for event in Parser::new(body) {
        match event {
            Event::Start(Tag::Heading { .. }) => heading = Some(String::new()),
            Event::Text(text) | Event::Code(text) if heading.is_some() => {
                heading.as_mut().expect("heading").push_str(&text);
            }
            Event::End(TagEnd::Heading(_)) => {
                let found = heading.take().is_some_and(|text| {
                    text.to_ascii_lowercase()
                        .split(|ch: char| !ch.is_ascii_alphanumeric())
                        .any(|word| word.trim_end_matches('s') == topic)
                });
                if found {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn yaml_code_blocks(body: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current = None;
    for event in Parser::new(body) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                if matches!(info.trim(), "yaml" | "yml") =>
            {
                current = Some(String::new());
            }
            Event::Text(text) => {
                if let Some(block) = &mut current {
                    block.push_str(&text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(block) = current.take() {
                    blocks.push(block);
                }
            }
            _ => {}
        }
    }
    blocks
}

fn has_rule_configuration(body: &str, rule_id: &str) -> bool {
    yaml_code_blocks(body).into_iter().any(|block| {
        let Ok(config) = serde_yaml::from_str::<serde_yaml::Value>(&block) else {
            return false;
        };
        config
            .get("rules")
            .and_then(serde_yaml::Value::as_sequence)
            .is_some_and(|rules| {
                rules.iter().any(|entry| {
                    no_mistakes_rule_kernel::config::rules::RuleDef::raw_id(|key| {
                        entry.get(key)?.as_str()
                    }) == Some(rule_id)
                })
            })
    })
}

#[test]
fn rule_configuration_check_requires_a_structural_rules_entry() {
    let rule = "example-rule";
    assert!(has_rule_configuration(
        "```yaml\nrules:\n  - rule: example-rule\n    severity: error\n```",
        rule
    ));
    for body in [
        "```yaml\nrules:\n  example-rule: true\n```",
        "```yaml\noptions:\n  rules:\n    - rule: example-rule\n```",
        "```yaml\nrules:\n  - rule: example-rule\n  broken: [\n```",
        "```text\nrules:\n  - rule: example-rule\n```",
    ] {
        assert!(!has_rule_configuration(body, rule), "{body}");
    }
}

fn assert_rule_sections(root: &Path, rule_id: &str, body: &str, file: &str) {
    let lowercase_body = body.to_ascii_lowercase();
    for (section, markers) in [
        ("why and when", &["## why and when"][..]),
        (
            "behavior",
            &["## what it catches", "## what it requires"][..],
        ),
        (
            "valid example",
            &["## valid example", "compliant example:"][..],
        ),
        ("counterexample", &["counterexample"][..]),
    ] {
        assert!(
            markers.iter().any(|marker| lowercase_body.contains(marker)),
            "{file} needs {section} guidance"
        );
    }
    for forbidden in ["rules:\n", "no-mistakes-disable"] {
        assert!(
            !lowercase_body.contains(forbidden),
            "{file} keeps how-to content marked by {forbidden}"
        );
    }
    for heading in ["## fix", "## suppression", "## options"] {
        assert!(
            !lowercase_body.contains(heading),
            "{file} keeps a {heading} section"
        );
    }

    let reference = skill_reference(root, rule_id);
    assert!(
        has_rule_configuration(&reference, rule_id),
        "{rule_id} skill reference needs a YAML rules: configuration example"
    );
    for (contract, topic) in [
        ("fix", "fix"),
        ("suppression", "suppression"),
        ("options", "option"),
        ("defaults", "default"),
        ("effort", "effort"),
    ] {
        assert!(
            has_heading(&reference, topic),
            "{rule_id} skill reference needs a named {contract} section"
        );
    }
}

#[test]
fn no_mistakes_rules_have_docs() {
    let root = repo_root();
    let rule_ids = documented_rule_ids(&root);
    rule_inventory::assert_inventory(&root, &rule_ids);
    for rule_id in rule_ids {
        let file = format!("{rule_id}.md");
        let path = root.join("docs/rules").join(&file);
        assert!(path.exists(), "missing rule doc {}", path.display());
        let body = read(&path);
        assert!(
            body.contains(&format!("# `{rule_id}`")),
            "{file} needs a rule title"
        );
        assert_rule_sections(&root, &rule_id, &body, &file);
    }
}

#[test]
fn graph_edge_kinds_are_documented() {
    let root = repo_root();
    let body = read(&root.join("docs/graph-edges.md"));
    let edge_kinds = [
        "assertion-owner",
        "import",
        "type-import",
        "dynamic-import",
        "require",
        "test",
        "route",
        "queue-enqueue",
        "queue-worker",
        "route-test",
        "layout",
        "md",
        "workspace",
        "package",
        "ci",
        "http",
        "process",
        "asset",
        "react-render",
        "selector",
        "dotnet-using",
        "dotnet-ref",
        "dotnet-project",
        "python-import",
        "go-import",
        "rust-use",
        "ruby-require",
        "php-use",
        "trpc-call",
        "trpc-procedure",
    ];
    for edge_kind in edge_kinds {
        assert!(
            body.contains(&format!("`{edge_kind}`")),
            "missing {edge_kind}"
        );
    }
    assert!(body.contains("Examples And Counterexamples"));
    assert!(body.contains("Intentional Limits"));
}

#[test]
fn rule_docs_use_supported_option_examples() {
    let root = repo_root();
    let pages = docs_rule_pages::RulePages::load(&root);
    let cases = [
        (
            "postgres-lock-written-rows-only.md",
            ["checks:", "allow:", "writeSets:", "transactionLine:"].as_slice(),
            [].as_slice(),
        ),
        (
            "require-files-in-subdirs.md",
            ["packages:", "requiredFiles:", "requireAnyOf:"].as_slice(),
            ["roots:", "files:"].as_slice(),
        ),
        (
            "strict-package-layout.md",
            [
                "packages:",
                "sourceExtension:",
                "allowedRootFiles:",
                "allowedSubdirs:",
            ]
            .as_slice(),
            ["roots:", "requiredFiles:"].as_slice(),
        ),
        (
            "banned-renamed-files.md",
            ["bannedBasenames:", "name:", "message:", "extensions:"].as_slice(),
            ["banned:", "from:", "to:"].as_slice(),
        ),
        (
            "file-extension-policy.md",
            ["allowlist:", "scopes:", "bannedExtensions:"].as_slice(),
            ["allowed:"].as_slice(),
        ),
        (
            "require-storybook-stories.md",
            ["stories:", "includeAllReactNamedExports:"].as_slice(),
            [].as_slice(),
        ),
        (
            "tsconfig-alias-folder-mapping.md",
            ["tsconfig:", "mappings:", "prefix:", "root:"].as_slice(),
            [].as_slice(),
        ),
        (
            "unique-exports.md",
            ["uniqueAcrossTypesAndValues:"].as_slice(),
            ["strict:"].as_slice(),
        ),
        (
            "package-json-registry-only.md",
            ["scopes:", "lockfile:"].as_slice(),
            ["registry:"].as_slice(),
        ),
        (
            "pnpm-overrides-ban.md",
            ["packageExtensions"].as_slice(),
            [].as_slice(),
        ),
    ];

    for (file, required, forbidden) in cases {
        let rule_id = file.strip_suffix(".md").expect("rule file extension");
        let path = pages.rule_page_path(rule_id);
        let body = read(&path);
        for needle in required {
            assert!(body.contains(needle), "{file} missing `{needle}`");
        }
        for needle in forbidden {
            assert!(!body.contains(needle), "{file} still contains `{needle}`");
        }
    }
}

pub(super) fn assert_run_command_policy_docs(root: &std::path::Path, rule: &str) {
    assert!(rule_ids_from_source(root).contains(rule));
    let page = read(&crate::docs_rule_pages::RulePages::load(root).rule_page_path(rule));
    for needle in [
        "commands:",
        "requireArgs:",
        "requireAnyArgs:",
        "forbidArgPatterns:",
        "gh-api-argument-safety",
        "no-mistakes-disable-next-line",
        "no-mistakes-disable-line",
        "no-mistakes-disable-file",
    ] {
        assert!(page.contains(needle), "missing {needle}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn github_actions_workflow_script_paths_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS;
    assert_eq!(rule, "github-actions-workflow-script-paths");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let page = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for needle in [
        "scriptDirs:",
        "paths-ignore",
        "unanalyzable",
        "no-mistakes-disable-next-line",
        "no-mistakes-disable-line",
        "no-mistakes-disable-file",
    ] {
        assert!(page.contains(needle), "missing {needle}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn postgres_explain_write_rollback_docs_are_reachable_from_check_surfaces() {
    let root = repo_root();
    for (page, link) in [
        (
            "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
            "../../rules/postgres-explain-write-rollback.md",
        ),
        (
            "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
            "../rules/postgres-explain-write-rollback.md",
        ),
        ("docs/rules/README.md", "postgres-explain-write-rollback.md"),
    ] {
        assert!(
            read(&root.join(page)).contains(&format!("]({link})")),
            "{page}"
        );
    }
}

#[test]
fn test_correspondence_documents_configuration_and_check_surfaces() {
    let root = repo_root();
    let rule = no_mistakes::codebase::rules::TEST_CORRESPONDENCE;
    assert!(rule_ids_from_source(&root).contains(rule));
    let page = read(&docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for section in [
        "## Valid example",
        "## Counterexample",
        "## Fix",
        "## Options",
        "## Suppression",
        "## Baseline",
    ] {
        assert!(page.contains(section), "{section}");
    }
    for doc in [
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
    ] {
        assert!(read(&root.join(doc)).contains(rule), "{doc}");
    }
}

#[test]
fn check_baseline_ratchet_flag_is_documented_with_its_config_and_node_api() {
    let root = repo_root();
    for (path, contract) in [
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md", "--write-baseline"),
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md", "--allow-growth"),
        ("docs/configuration/README.md", "(baseline-ratchet.md)"),
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/baseline-ratchet.md", "baselineRatchet:"),
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/baseline-ratchet.md", "--allow-growth"),
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md", "`writeCheckBaselineJson`"),
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md", "`WriteCheckBaselineOptions`"),
        ("plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md", "`CheckBaselineGrowth`"),
    ] {
        assert!(
            read(&root.join(path)).contains(contract),
            "{path} omits {contract}"
        );
    }
}

#[test]
fn registry_comparison_documents_both_extractors_and_uncertainty() {
    let root = repo_root();
    let reference = skill_reference(&root, "finite-set-consistency");
    for option in [
        "ts-literal-union",
        "ts-const-object-values",
        "excludeValues",
        "unanalyzable",
    ] {
        assert!(reference.contains(option), "missing {option}");
    }
}

#[test]
fn loading_boundary_rule_documents_helper_configuration() {
    let root = repo_root();
    let rule = "nextjs-no-interrupt-below-loading";
    assert!(documented_rule_ids(&root).contains(rule));
    assert!(skill_reference(&root, rule).contains("interruptHelpers"));
    assert!(read(&root.join("docs/node-api.md")).contains(rule));
}
