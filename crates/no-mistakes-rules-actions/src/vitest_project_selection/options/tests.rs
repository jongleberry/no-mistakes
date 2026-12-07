use super::super::{Options, ProjectOption};
use super::{compile, NameFilters};

#[test]
fn options_require_unique_projects_and_known_name_filters() {
    let empty = Options::default();
    assert!(compile(&empty).unwrap().projects.is_empty());
    let duplicated = Options {
        projects: vec![
            ProjectOption {
                project: "widgets".to_string(),
                workflows: vec![".github/workflows/widgets.yml".to_string()],
                name_filters: None,
            },
            ProjectOption {
                project: "widgets".to_string(),
                workflows: vec![".github/workflows/items.yml".to_string()],
                name_filters: Some("reject".to_string()),
            },
        ],
    };
    assert!(compile(&duplicated)
        .unwrap_err()
        .to_string()
        .contains("duplicated"));
    let unknown = Options {
        projects: vec![ProjectOption {
            project: "items".to_string(),
            workflows: vec![".github/workflows/items.yml".to_string()],
            name_filters: Some("ignore".to_string()),
        }],
    };
    assert!(compile(&unknown)
        .unwrap_err()
        .to_string()
        .contains("nameFilters"));
    let empty_project = Options {
        projects: vec![ProjectOption {
            project: " ".to_string(),
            workflows: vec![".github/workflows/widgets.yml".to_string()],
            name_filters: None,
        }],
    };
    assert!(compile(&empty_project)
        .unwrap_err()
        .to_string()
        .contains("project"));
    let empty_workflows = Options {
        projects: vec![ProjectOption {
            project: "widgets".to_string(),
            workflows: Vec::new(),
            name_filters: None,
        }],
    };
    assert!(compile(&empty_workflows)
        .unwrap_err()
        .to_string()
        .contains("workflows"));
    let escaped = Options {
        projects: vec![ProjectOption {
            project: "widgets".to_string(),
            workflows: vec!["../widgets.yml".to_string()],
            name_filters: None,
        }],
    };
    assert!(compile(&escaped)
        .unwrap_err()
        .to_string()
        .contains("relative"));
    let allow = compile(&Options {
        projects: vec![ProjectOption {
            project: " widgets ".to_string(),
            workflows: vec![" ./.github/workflows/widgets.yml ".to_string()],
            name_filters: Some(" allow ".to_string()),
        }],
    })
    .unwrap();
    assert_eq!(allow.projects[0].name_filters, NameFilters::Allow);
    assert_eq!(allow.projects[0].project, "widgets");
}
