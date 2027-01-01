use super::report_in;

fn rooted(files: &[&str]) -> Vec<(String, Vec<String>)> {
    report_in("skills-rooted", files)
        .skills
        .into_iter()
        .map(|skill| (skill.name, skill.files))
        .collect()
}

#[test]
fn a_queue_glob_that_already_carries_the_project_root_still_matches() {
    let file = "services/api/src/jobs/run.ts";
    assert_eq!(
        rooted(&[file]),
        vec![("queue-rules".to_string(), vec![file.to_string()])]
    );
}

#[test]
fn a_root_workflow_dir_matches_direct_yaml_children_only() {
    assert_eq!(
        rooted(&["ci.yml"]),
        vec![(
            "github-actions-rules".to_string(),
            vec!["ci.yml".to_string()]
        )]
    );
    assert!(rooted(&["sub/ci.yml"]).is_empty());
}

#[test]
fn an_action_dir_covers_everything_beneath_it() {
    let file = "local-actions/setup/action.yml";
    assert_eq!(
        rooted(&[file]),
        vec![("github-actions-rules".to_string(), vec![file.to_string()])]
    );
    assert!(rooted(&["services/api/README.md"]).is_empty());
}

#[test]
fn rule_named_checks_sharing_one_command_each_keep_their_skill() {
    let report = report_in("skills-shared-command", &["docs/both.txt"]);
    assert_eq!(
        report.checks.len(),
        1,
        "the two checks merge into one command"
    );
    let skills: Vec<_> = report.skills.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(skills, ["dependency-rules", "postgresql-rules"]);
}
