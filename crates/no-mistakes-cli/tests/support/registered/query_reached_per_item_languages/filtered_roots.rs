use super::{ctx, sinks, DotnetProjectConfig};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig, Unanalyzable,
};
use no_mistakes_register_quality::ts_graph::query_reached_per_item_languages::selection::{
    filtered, rooted_files,
};
use no_mistakes_rules_quality::query_reached_per_item::empty_roots;
use std::path::PathBuf;

#[test]
fn a_path_filter_that_excludes_every_file_of_a_language_is_not_an_empty_root() {
    let root = PathBuf::from("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.python.packages = vec!["python".into()];
    let rule = RuleDef {
        rule: "query-reached-per-item".into(),
        scope: Some(RuleScope::Repository),
        exclude: vec!["python/**".into()],
        ..RuleDef::default()
    };
    let filter = RulePathFilter::new(&root, &config, &rule).unwrap();
    let languages = ["python".to_string()];
    let rooted =
        rooted_files(&root, &config, &languages, &[root.join("python/worker.py")]).unwrap();
    assert!(filtered(&rooted.selected, &filter).is_empty());
    let sinks = sinks();
    let ctx = ctx(&sinks, Unanalyzable::Report);
    let findings = empty_roots::unmatched(&languages, &rooted.rooted, &ctx);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn project_exclusions_do_not_turn_a_dotnet_root_into_a_missing_root() {
    let root = PathBuf::from("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.dotnet.projects.insert(
        "api".into(),
        DotnetProjectConfig {
            project: "csharp/api.csproj".into(),
            include: Vec::new(),
            exclude: vec!["csharp/**".into()],
            test: false,
        },
    );
    let languages = ["dotnet".to_owned()];
    let selection =
        rooted_files(&root, &config, &languages, &[root.join("csharp/Api.cs")]).unwrap();
    assert!(selection.selected.is_empty());
    assert_eq!(selection.rooted.len(), 1);
}
