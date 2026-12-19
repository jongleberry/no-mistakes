//! `skill`: prints a bundled skill file, lists skills, and rejects unknown names.
use crate::common::{run, stdout};
use no_mistakes::skills::{skill_document, skill_names};
use serde_json::Value;

#[test]
fn a_named_skill_prints_its_whole_skill_md_and_nothing_else() {
    let names = skill_names();
    assert!(names.len() >= 16, "{names:?}");
    for name in names {
        let output = run(&["skill", name]);
        assert!(output.status.success(), "{name}: {output:?}");
        let expected = skill_document(name).unwrap().text;
        assert_eq!(stdout(&output), expected, "{name}");
        assert!(stdout(&output).starts_with(&format!("---\nname: {name}\n")));
    }
}

#[test]
fn no_name_lists_every_skill_with_its_description() {
    let output = run(&["skill"]);
    assert!(output.status.success(), "{output:?}");
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    let names: Vec<&str> = lines
        .iter()
        .map(|l| l.split(": ").next().unwrap())
        .collect();
    assert_eq!(names, skill_names());
    let queue = lines
        .iter()
        .find(|l| l.starts_with("queue-rules: "))
        .unwrap();
    assert!(
        queue.contains("Load before writing or reviewing background work"),
        "{queue}"
    );
}

#[test]
fn json_format_lists_skills_and_returns_one_document() {
    let list: Value = serde_json::from_slice(&run(&["skill", "--format", "json"]).stdout).unwrap();
    let skills = list["skills"].as_array().unwrap();
    assert_eq!(skills.len(), skill_names().len());
    assert!(skills
        .iter()
        .all(|s| s["name"].is_string() && s["description"].is_string()));
    assert!(skills.iter().all(|s| s.get("text").is_none()));

    let one: Value =
        serde_json::from_slice(&run(&["skill", "rust-rules", "--format", "json"]).stdout).unwrap();
    assert_eq!(one["name"], "rust-rules");
    assert!(one["description"]
        .as_str()
        .unwrap()
        .starts_with("Load before writing or reviewing Rust"));
    assert!(one["text"]
        .as_str()
        .unwrap()
        .starts_with("---\nname: rust-rules\n"));
}

#[test]
fn an_unknown_name_fails_and_lists_the_valid_skill_names() {
    // A check rule id is not a skill name; the error still lists the skills.
    for name in ["postgres-no-offset", "nope"] {
        let output = run(&["skill", name]);
        assert!(!output.status.success(), "{name}: {output:?}");
        assert!(output.stdout.is_empty(), "{name}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("unknown skill `{name}`")),
            "{stderr}"
        );
        for skill in skill_names() {
            assert!(stderr.contains(skill), "{skill} missing from:\n{stderr}");
        }
    }
}
