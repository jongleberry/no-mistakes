use super::*;
use crate::config::v2::schema::Project;
use crate::fx::fx_map;

fn projects_with_routes(routes: Vec<String>) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "backend".to_string(),
        Project {
            type_: Some(ProjectType::Server),
            root: Some("backend".to_string()),
            routes,
            ..Default::default()
        },
    );
    config
}

#[test]
fn missing_closure_data_preserves_warning_eligibility() {
    let root = std::env::current_dir().unwrap();
    let projects =
        ServerWarningProjects::new(&root, &projects_with_routes(vec!["api/**".into()])).unwrap();
    assert!(projects.includes_change(&root.join("backend/workers/email.ts"), None));
}

#[test]
fn route_closure_controls_warning_eligibility() {
    let root = std::env::current_dir().unwrap();
    let projects =
        ServerWarningProjects::new(&root, &projects_with_routes(vec!["api/**".into()])).unwrap();
    let mut closures: FxHashMap<String, PathSet> = fx_map();
    closures.insert("backend".to_string(), PathSet::default());
    assert!(!projects.includes_change(&root.join("backend/workers/email.ts"), Some(&closures),));
    assert!(!projects.includes_change(&root.join("web/app/page.tsx"), Some(&closures)));
}
