use super::policy;
use super::*;
use std::collections::HashSet;

#[test]
fn multiple_root_dependabot_entries_name_their_update_index() {
    let opts = Options {
        permanent_packages: vec![super::PermanentPackage {
            name: "acme-lib".to_string(),
            reason: "first-party".to_string(),
            pattern: None,
        }],
        ..Default::default()
    };
    let snapshot = policy::Snapshot {
        exclude: vec![policy::ExcludeEntry::Name("acme-lib".to_string())],
        cooldown: Some(vec![
            policy::CooldownPolicy {
                entries: vec![policy::CooldownEntry::Pattern("acme-lib".to_string())],
                include: Vec::new(),
                update_index: 0,
            },
            policy::CooldownPolicy {
                entries: Vec::new(),
                include: Vec::new(),
                update_index: 1,
            },
        ]),
        manifest_names: HashSet::from(["acme-lib".to_string()]),
        ..Default::default()
    };

    let messages = policy::check_with_complete_names(&opts, &snapshot, true)
        .into_iter()
        .map(|issue| issue.message)
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        vec!["\"acme-lib\" is not covered by npm updates[1].cooldown.exclude"]
    );
}

#[test]
fn cooldown_include_delays_only_listed_packages() {
    let opts = Options {
        permanent_packages: vec![
            super::PermanentPackage {
                name: "acme-lib".to_string(),
                reason: "first-party".to_string(),
                pattern: None,
            },
            super::PermanentPackage {
                name: "acme-other".to_string(),
                reason: "first-party".to_string(),
                pattern: None,
            },
        ],
        ..Default::default()
    };
    let snapshot = policy::Snapshot {
        exclude: vec![
            policy::ExcludeEntry::Name("acme-lib".to_string()),
            policy::ExcludeEntry::Name("acme-other".to_string()),
        ],
        cooldown: Some(vec![policy::CooldownPolicy {
            entries: Vec::new(),
            include: vec![policy::CooldownEntry::Pattern("acme-lib".to_string())],
            update_index: 0,
        }]),
        manifest_names: HashSet::from(["acme-lib".to_string(), "acme-other".to_string()]),
        ..Default::default()
    };

    let messages = policy::check_with_complete_names(&opts, &snapshot, true)
        .into_iter()
        .map(|issue| issue.message)
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        vec!["\"acme-lib\" is not covered by npm cooldown.exclude"]
    );
}

#[test]
fn multiple_root_entries_name_the_entry_in_glob_findings() {
    let opts = Options {
        permanent_packages: vec![super::PermanentPackage {
            name: "acme-lib".to_string(),
            reason: "first-party".to_string(),
            pattern: None,
        }],
        ..Default::default()
    };
    let snapshot = policy::Snapshot {
        exclude: vec![policy::ExcludeEntry::Name("acme-lib".to_string())],
        cooldown: Some(vec![
            policy::CooldownPolicy {
                entries: vec![policy::CooldownEntry::Pattern("acme-lib".to_string())],
                include: Vec::new(),
                update_index: 0,
            },
            policy::CooldownPolicy {
                entries: vec![policy::CooldownEntry::Pattern("*@1.0.0".to_string())],
                include: Vec::new(),
                update_index: 1,
            },
        ]),
        manifest_names: HashSet::from(["acme-lib".to_string()]),
        ..Default::default()
    };

    let messages = policy::check_with_complete_names(&opts, &snapshot, true)
        .into_iter()
        .map(|issue| issue.message)
        .collect::<Vec<_>>();
    let body = messages.join("\n");
    assert!(
        body.contains("in updates[1].cooldown.exclude must be a non-empty package-name pattern"),
        "{body}"
    );
}
