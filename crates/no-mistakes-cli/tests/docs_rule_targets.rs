use super::docs_rule_snippet_execution::docs_rule_snippets::fences;
use no_mistakes::codebase::rules::rule_target_errors;
use no_mistakes::config::v2::NoMistakesConfig;
use serde_yaml::{Mapping, Value};
use std::path::{Path, PathBuf};

/// Shown on purpose as an entry that stops the run.
const COUNTEREXAMPLE: &str = "never runs because it has no target";

fn markdown_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            files.push(path);
        }
    }
}

/// Entries of a full configuration example whose target stops the run.
/// Projects that the example only names count as declared.
fn untargeted_entries(code: &str) -> Vec<String> {
    let mut document = match serde_yaml::from_str::<Value>(code) {
        Ok(Value::Mapping(document)) => document,
        // A `.no-mistakes/rules/` file lists the entries without a `rules` key.
        Ok(entries @ Value::Sequence(_)) => Mapping::from_iter([("rules".into(), entries)]),
        _ => return Vec::new(),
    };
    let Some(Value::Sequence(rules)) = document.get("rules").cloned() else {
        return Vec::new();
    };
    let projects: Mapping = rules
        .iter()
        .filter_map(|rule| rule.get("projects")?.as_sequence())
        .flatten()
        .map(|name| (name.clone(), Value::Mapping(Mapping::new())))
        .collect();
    document.insert("projects".into(), Value::Mapping(projects));
    document.retain(|key, _| matches!(key.as_str(), Some("projects" | "tests" | "rules")));
    rules
        .into_iter()
        .filter_map(|rule| {
            if rule.get("file").is_some() {
                return None; // a finding in a sample report
            }
            let id = no_mistakes_rule_kernel::config::rules::RuleDef::raw_id(|key| {
                rule.get(key)?.as_str()
            })?
            .to_string();
            document.insert("rules".into(), Value::Sequence(vec![rule.clone()]));
            let config: NoMistakesConfig =
                serde_yaml::from_value(Value::Mapping(document.clone())).ok()?;
            let entry = &config.rules[0];
            let (_, error) = rule_target_errors(&config, entry).pop()?;
            entry.enabled.then(|| format!("{id} {error}"))
        })
        .collect()
}

#[test]
fn documented_rule_entries_have_a_target() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    markdown_files(&root.join("plugins/no-mistakes/skills"), &mut files);
    markdown_files(&root.join("docs/rules"), &mut files);
    files.sort();
    let mut checked = 0;
    let mut untargeted = Vec::new();
    for file in files {
        let body = std::fs::read_to_string(&file).unwrap();
        for (_, code) in fences(&body) {
            if code.contains(COUNTEREXAMPLE) {
                continue;
            }
            checked += usize::from(code.contains("rule:"));
            let page = file.strip_prefix(&root).unwrap().display().to_string();
            untargeted.extend(
                untargeted_entries(&code)
                    .into_iter()
                    .map(|rule| format!("{page}: {rule}")),
            );
        }
    }
    assert!(checked > 200, "only {checked} examples were found");
    assert!(
        untargeted.is_empty(),
        "examples that stop the run:\n{}",
        untargeted.join("\n")
    );
}

#[test]
fn an_example_entry_with_a_wrong_target_is_found() {
    let untargeted = "rules:\n  - rule: unique-exports\n    include: [\"src/**\"]\n";
    assert!(untargeted_entries(untargeted)[0].contains("has no target"));
    let fragment = "- rule: unique-exports\n";
    assert!(untargeted_entries(fragment)[0].contains("has no target"));
    let unread = "rules:\n  - rule: unique-exports\n    scope: repository\n    tests:\n      vitest: [unit]\n";
    assert!(untargeted_entries(unread)[0].contains("never reads"));
    let targeted = "rules:\n  - rule: unique-exports\n    projects: [web]\n";
    assert!(untargeted_entries(targeted).is_empty());
}
