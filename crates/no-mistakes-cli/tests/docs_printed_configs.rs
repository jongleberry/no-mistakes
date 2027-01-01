//! Runs the configuration printed on every rule page exactly as it is printed.
//!
//! `docs_rule_snippet_execution` runs the examples with a configuration it builds
//! itself, so a page could print one that no command accepts (#8797, #8800).

use crate::docs_rule_snippet_execution::docs_rule_snippets as snippets;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

type Files = Vec<(String, String)>;

/// Top-level keys that make a YAML example a no-mistakes configuration.
const CONFIG_KEYS: &[&str] = &[
    "effects",
    "effort",
    "filesystem",
    "infra",
    "postgresCatalog",
    "projects",
    "queues",
    "reportUnusedAllowEntries",
    "reportUnusedDisableDirectives",
    "rules",
    "testPlan",
    "tests",
    "unanalyzable",
    "unanalyzableSql",
];

/// Keys of a workflow, an action, a job or a step, for examples without a file name.
const ACTIONS_KEYS: &[&str] = &[
    "defaults",
    "description",
    "env",
    "inputs",
    "jobs",
    "name",
    "on",
    "permissions",
    "run",
    "runs",
    "steps",
    "uses",
    "with",
];

/// First line of an example that shows only some lines of a file.
const PARTIAL: &str = "# Partial: ";

/// Configurations printed to show the error they give: page and error text.
const PRINTED_ERRORS: &[(&str, &str)] = &[
    (
        "references/rules/no-mistakes-config.md",
        "unknown field `unknownKey`",
    ),
    (
        "references/rules/README.md",
        "(rule `unique-exports`) has no target, so it never runs",
    ),
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Whether every key belongs to GitHub Actions, in a mapping or a list of steps.
fn is_actions_yaml(yaml: &serde_yaml::Value) -> bool {
    match yaml {
        serde_yaml::Value::Sequence(steps) => steps.iter().all(is_actions_yaml),
        serde_yaml::Value::Mapping(map) => map
            .keys()
            .all(|key| key.as_str().is_some_and(|key| ACTIONS_KEYS.contains(&key))),
        _ => false,
    }
}

fn names_its_file(code: &str) -> bool {
    let name = regex::Regex::new(r"(?m)^# [\w./@-]+\.ya?ml\b").unwrap();
    name.is_match(code)
}

/// The fence as a file set that starts with `.no-mistakes.yml`, or `None` when
/// it holds some other YAML file. An error for a fence that is neither, so a
/// misspelled key cannot hide a configuration.
fn printed_config(code: &str) -> Result<Option<String>, String> {
    if code.lines().any(|line| line.trim() == "# .no-mistakes.yml") {
        return Ok(Some(code.to_owned()));
    }
    let lists_rules = code
        .lines()
        .any(|line| line.trim_start().starts_with("- rule:"));
    match serde_yaml::from_str::<serde_yaml::Value>(code) {
        Ok(serde_yaml::Value::Sequence(_)) if lists_rules => {
            Ok(Some(format!("# .no-mistakes.yml\nrules:\n{code}")))
        }
        Ok(serde_yaml::Value::Mapping(map))
            if map
                .keys()
                .filter_map(serde_yaml::Value::as_str)
                .any(|key| CONFIG_KEYS.contains(&key)) =>
        {
            Ok(Some(format!("# .no-mistakes.yml\n{code}")))
        }
        _ if lists_rules => Err("lists rules but is not a configuration".to_owned()),
        Ok(yaml) if is_actions_yaml(&yaml) => Ok(None),
        _ if names_its_file(code) || code.starts_with(PARTIAL) => Ok(None),
        _ => Err(format!(
            "is no configuration: correct the key, name the file, or start with `{PARTIAL}<where it goes>`"
        )),
    }
}

/// Saved files, each with the path comment the snippet helper reads.
fn saved_files(tree: &str) -> Files {
    let root = repo_root().join("fixtures/docs-coverage").join(tree);
    let files: Files = ignore::WalkBuilder::new(&root)
        .standard_filters(false)
        .build()
        .map(Result::unwrap)
        .filter(|entry| entry.path().is_file())
        .map(|entry| {
            let name = entry.path().strip_prefix(&root).unwrap();
            let body = std::fs::read_to_string(entry.path()).unwrap();
            let lang = name.extension().unwrap().to_str().unwrap().to_owned();
            (lang, format!("// {}\n{body}", name.display()))
        })
        .collect();
    assert!(!files.is_empty(), "{}: no saved files", root.display());
    files
}

/// Files a configuration keeps inside `.no-mistakes/`. That folder holds only
/// configuration, so creating them shows whether the page's path can be used.
fn files_in_config_folder(config: &str) -> Files {
    let path = regex::Regex::new(r"\.no-mistakes/[\w./-]+\.json").unwrap();
    path.find_iter(config)
        .map(|found| {
            let body = r#"{"version": 1, "entries": []}"#;
            ("json".to_owned(), format!("// {}\n{body}", found.as_str()))
        })
        .collect()
}

/// `check` without `--config`, so it finds the configuration as a user's run does.
fn check(root: &Path) -> Result<Value, String> {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "check", "--format", "json", "--root"])
        .arg(root)
        .output()
        .map_err(|error| error.to_string())?;
    serde_json::from_slice(&output.stdout)
        .map_err(|_| String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

fn run_printed(config: &str, mut files: Files) -> Result<Value, String> {
    files.extend(files_in_config_folder(config));
    files.push(("yaml".to_owned(), config.to_owned()));
    check(snippets::materialize_snippet("", &files).path())
}

/// Every page of a rule folder: the page of each rule, the pages `SKILL.md` and
/// the folder's README link to, and the pages those link to in turn.
fn rule_pages(folder: &str) -> BTreeMap<String, String> {
    let root = repo_root();
    let link = regex::Regex::new(r"\]\((?:references/rules/)?([a-z0-9-]+)\.md").unwrap();
    let links = |body: &str| -> Vec<String> {
        link.captures_iter(body)
            .map(|found| found[1].to_owned())
            .collect()
    };
    let skill = root.join("plugins/no-mistakes/skills/no-mistakes/SKILL.md");
    let mut queue = links(&std::fs::read_to_string(skill).unwrap());
    queue.extend(crate::docs_coverage::rule_ids_from_source(&root));
    queue.push("README".to_owned());
    let mut pages = BTreeMap::new();
    while let Some(name) = queue.pop() {
        if pages.contains_key(&name) {
            continue;
        }
        // Examples inside a page can link to files that do not exist.
        let path = root.join(folder).join(format!("{name}.md"));
        if let Ok(body) = std::fs::read_to_string(path) {
            queue.extend(links(&body));
            pages.insert(name, body);
        }
    }
    pages
}

/// Every YAML example of every rule page: `page:line` and the example.
fn printed_yaml() -> Vec<(String, String)> {
    let mut examples = Vec::new();
    for folder in [
        "docs/rules",
        "plugins/no-mistakes/skills/no-mistakes/references/rules",
    ] {
        for (name, body) in rule_pages(folder) {
            for (lang, code) in snippets::fences(&body) {
                if matches!(lang.as_str(), "yaml" | "yml") {
                    let line = body.find(&code).map_or(0, |at| body[..at].lines().count());
                    examples.push((format!("{folder}/{name}.md:{}", line + 1), code));
                }
            }
        }
    }
    examples
}

fn load_error(label: &str, code: &str, workspace: &Files) -> Option<String> {
    let error = match printed_config(code) {
        Ok(None) => return None,
        Ok(Some(config)) => run_printed(&config, workspace.clone()).err()?,
        Err(error) => error,
    };
    Some(format!("{label}: {error}"))
}

#[test]
fn every_printed_configuration_loads() {
    let examples = printed_yaml();
    let workspace = saved_files("printed-configs");
    // Four chunks, so at most four commands run at once.
    let failures: Vec<String> = examples
        .par_chunks(examples.len().div_ceil(4))
        .flat_map_iter(|chunk| {
            chunk
                .iter()
                .filter_map(|(label, code)| load_error(label, code, &workspace))
        })
        .collect();
    let expected = |failure: &&String| {
        PRINTED_ERRORS
            .iter()
            .any(|(page, error)| failure.contains(page) && failure.contains(error))
    };
    let (shown, broken): (Vec<_>, Vec<_>) = failures.iter().partition(expected);
    assert!(
        broken.is_empty(),
        "print the whole configuration, with every project and effect it names:\n{}",
        broken
            .iter()
            .map(|failure| failure.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert_eq!(shown.len(), PRINTED_ERRORS.len(), "{shown:?}");
}

#[test]
fn only_configurations_are_run() {
    for (code, config) in [
        ("rules:\n  - rule: complexity", true),
        ("- rule: complexity\n  scope: repository", true),
        ("queues:\n  unboundedJobRetention: true", true),
        ("# .no-mistakes.yml\nrules: []\n# src/a.ts\nx();", true),
        ("on: push\njobs: {}", false),
        ("- uses: actions/checkout@v4\n- run: pnpm test", false),
        ("# pnpm-workspace.yaml\npackages: [apps/*]", false),
        (
            "# Partial: under `options`\nallow:\n  - table: orders",
            false,
        ),
    ] {
        assert_eq!(printed_config(code).unwrap().is_some(), config, "{code}");
    }
    for unknown in [
        "analysis:\n  unanalyzable: report",
        "allow:\n  - table: orders",
        "on: push\njob: {}",
        "- table: orders",
        "just text",
        "rules:\n- rule: a\n  b: c: d",
    ] {
        assert!(printed_config(unknown).is_err(), "{unknown}");
    }
}

/// `rule file:line` for every finding and advisory, sorted.
fn results(report: &Value) -> Vec<String> {
    assert_eq!(report["incomplete"].as_array().map_or(0, Vec::len), 0);
    let mut found: Vec<String> = ["rules", "codebase", "advisories"]
        .iter()
        .filter_map(|channel| report[channel].as_array())
        .flatten()
        .map(|finding| {
            format!(
                "{} {}:{}",
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap_or_default(),
                finding["line"].as_u64().unwrap_or_default()
            )
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The printed configuration containing `text`, run on the rule's saved files.
fn run_on_saved_files(rule: &str, text: &str) -> Vec<String> {
    let page = load_page(rule);
    let config = snippets::fences(&page)
        .into_iter()
        .filter(|(lang, code)| lang == "yaml" && code.contains(text))
        .find_map(|(_, code)| printed_config(&code).unwrap())
        .unwrap_or_else(|| panic!("{rule}: no printed configuration has {text}"));
    let files = saved_files(&format!("printed-examples/{rule}"));
    results(&run_printed(&config, files).unwrap())
}

fn load_page(rule: &str) -> String {
    snippets::load_page(&snippets::RulePages::load(&repo_root()), rule).body
}

#[test]
fn printed_exceptions_are_needed_and_exact() {
    // An entry that excuses nothing would add an `unused-allow-entry` advisory.
    assert_eq!(
        run_on_saved_files("lockfile-allowlist", "allowed:"),
        ["lockfile-allowlist tools/package-lock.json:1"]
    );
    assert_eq!(
        run_on_saved_files("test-email-domain-policy", "allowedEmailPatterns:"),
        ["test-email-domain-policy tests/contact.test.ts:2"]
    );
}

#[test]
fn printed_scopes_select_the_files_the_page_describes() {
    assert_eq!(
        run_on_saved_files("playwright-unique-test-ids", "all-apps"),
        [
            "playwright-unique-test-ids apps/admin/app/page.tsx:4",
            "playwright-unique-test-ids apps/web/app/page.tsx:4",
        ]
    );
    assert_eq!(
        run_on_saved_files("vitest-test-correspondence", "duplicateStemGroup:"),
        ["vitest-test-correspondence src/untested.ts:1"]
    );
}

/// The rule's findings on the page's own examples under its own options.
fn run_examples(rule: &str, files: &Files) -> Vec<String> {
    let config = snippets::rule_config_yaml(&load_page(rule), rule);
    let project = snippets::materialize_snippet(&config, files);
    snippets::run_rule(project.path(), rule).unwrap()
}

fn section(rule: &str, heading: &str) -> Files {
    let files = snippets::fences(&snippets::heading_section(&load_page(rule), heading));
    assert!(!files.is_empty(), "{rule}: {heading} has no example");
    files
}

#[test]
fn printed_fixes_are_accepted() {
    let bounded = "postgres-bounded-statements";
    let counterexample = section(bounded, "Counterexample");
    let unfixed = run_examples(bounded, &counterexample);
    assert!(
        unfixed
            .iter()
            .any(|hit| hit.starts_with("db/queries.sql:3:")),
        "the unfixed DELETE must be reported: {unfixed:?}"
    );
    let (_, statement) = section(bounded, "Fix").remove(0);
    let fixed = vec![
        counterexample[0].clone(),
        // The page's `allow` entry for `currencies` is stale without its query.
        (
            "sql".to_owned(),
            format!("-- db/queries.sql\n{statement}\nSELECT code FROM currencies;"),
        ),
    ];
    assert_eq!(run_examples(bounded, &fixed), [] as [String; 0]);

    let enqueue = "queue-no-enqueue-in-transaction";
    let fix = section(enqueue, "Fix");
    assert_eq!(run_examples(enqueue, &fix), [] as [String; 0]);
}

#[test]
fn printed_catalog_suppression_covers_the_finding() {
    let rule = "postgres-column-naming";
    let mut catalog = section(rule, "Suppression");
    catalog.retain(|(lang, _)| lang == "jsonc");
    assert_eq!(run_examples(rule, &catalog), [] as [String; 0]);
    let directive = "// no-mistakes-disable-next-line postgres-column-naming";
    assert!(catalog[0].1.contains(directive));
    catalog[0].1 = catalog[0].1.replace(directive, "//");
    assert_eq!(run_examples(rule, &catalog).len(), 1);
}

// Named configurations are part of self-contained examples. The snippet
// materializer applies them only to the files in that example.
fn page_config(page: &str, rule: &str) -> String {
    use no_mistakes_rule_kernel::config::rules::RuleDef;

    for (lang, code) in snippets::fences(page) {
        if !matches!(lang.as_str(), "yaml" | "yml")
            || snippets::starts_with_path_comment(&lang, &code)
        {
            continue;
        }
        let Some(config) = printed_config(&code).unwrap_or_else(|err| panic!("{rule}: {err}"))
        else {
            continue;
        };
        let yaml: serde_yaml::Value = serde_yaml::from_str(&config).unwrap();
        if yaml["rules"].as_sequence().is_some_and(|rules| {
            rules
                .iter()
                .any(|entry| RuleDef::raw_id(|key| entry.get(key)?.as_str()) == Some(rule))
        }) {
            return config;
        }
    }
    panic!("{rule}: missing printed configuration")
}

#[test]
fn printed_configs_flag_counterexamples() {
    let root = repo_root();
    let pages = snippets::RulePages::load(&root);
    let failures: Vec<_> = crate::docs_coverage::rule_ids_from_source(&root)
        .par_iter()
        .flat_map_iter(|rule| {
            let page = snippets::load_page(&pages, rule);
            let files = snippets::counterexample_fences(&page.body);
            assert!(!files.is_empty(), "{rule}: missing counterexample");
            let config = page_config(&page.body, rule);
            let mut failures = Vec::new();
            for (index, fences) in snippets::snippet_runs(&files) {
                let paths = snippets::named_paths(&fences);
                let result = snippets::run_example(rule, &config, &fences);
                if !result.as_ref().is_ok_and(|hits| hits.iter().any(|hit| {
                    paths.is_empty() || paths.iter().any(|path| hit.starts_with(&format!("{path}:")))
                })) {
                    failures.push(format!("{rule}.md Counterexample[{index}] expected a finding in {paths:?}, got {result:?}"));
                }
            }
            failures
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
