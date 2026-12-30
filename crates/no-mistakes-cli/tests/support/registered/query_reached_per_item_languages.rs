use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::rules::query_reached_per_item::languages::{collect, root_entries};
use crate::config::v2::schema::{
    DotnetProjectConfig, EffectKindConfig, EffectTargetConfig, RuleDef, RuleScope,
};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use crate::registration::quality::ts_graph::query_reached_per_item_languages::selection::{
    filtered, rooted_files, Files,
};
use crate::registration::quality::ts_graph::query_reached_per_item_languages::sink_list;
use no_mistakes_rule_kernel::effect_policy::{known, QueryReachedPerItemOptions as Options};
use no_mistakes_rules_graph_policy::query_reached_per_item::config::validate;
use no_mistakes_rules_quality::query_reached_per_item::{Ctx, Sink};
use std::path::{Path, PathBuf};

mod filtered_roots;

fn selected_files(
    root: &Path,
    config: &NoMistakesConfig,
    languages: &[String],
    visible: &[PathBuf],
    filter: &RulePathFilter,
) -> Files {
    filtered(
        &rooted_files(root, config, languages, visible)
            .unwrap()
            .selected,
        filter,
    )
}

fn sinks() -> Vec<Sink> {
    vec![Sink {
        kind: "store".to_string(),
        module: "example.store".to_string(),
        export: "read_row".to_string(),
    }]
}

fn ctx(sinks: &[Sink], policy: Unanalyzable) -> Ctx<'_> {
    Ctx {
        sinks,
        message: "per-item call reaches a configured effect sink; batch the helper, merge the lookup, or add a justified suppression",
        rule_message: None,
        unanalyzable: policy,
        allow: &[],
        usage: None,
    }
}

#[test]
fn language_ids_roots_and_session_requirement() {
    for language in [
        "python", "go", "rust", "rails", "php", "java", "kotlin", "elixir", "dart", "swift",
        "dotnet",
    ] {
        assert!(known(language), "{language}");
    }
    assert!(!known("typescript"));
    let mut config = NoMistakesConfig::default();
    config.tests.python.packages = vec!["python".into()];
    config.tests.go.modules = vec!["go".into()];
    config.tests.rust.packages = vec!["rust".into()];
    config.tests.rails.apps = vec!["ruby".into()];
    config.tests.php.apps = vec!["php".into()];
    config.tests.java.packages = vec!["java".into()];
    config.tests.kotlin.packages = vec!["kotlin".into()];
    config.tests.elixir.apps = vec!["elixir".into()];
    config.tests.dart.packages = vec!["dart".into()];
    config.tests.swift.packages = vec!["swift".into()];
    config.tests.dotnet.projects.insert(
        "api".into(),
        DotnetProjectConfig {
            project: "csharp/api.csproj".into(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        },
    );
    for language in [
        "python", "go", "rust", "rails", "php", "java", "kotlin", "elixir", "dart", "swift",
        "dotnet",
    ] {
        assert!(!root_entries(&config, language).is_empty(), "{language}");
    }
    let root = PathBuf::from("/repo");
    let mut rule = RuleDef {
        rule: "query-reached-per-item".into(),
        scope: Some(RuleScope::Repository),
        exclude: vec!["python/**".into()],
        ..RuleDef::default()
    };
    let filter = RulePathFilter::new(&root, &config, &rule).unwrap();
    let visible = vec![root.join("python/worker.py"), root.join("go/worker.go")];
    let excluded = selected_files(
        &root,
        &config,
        &["python".into(), "python".into()],
        &visible,
        &filter,
    );
    assert!(excluded.is_empty());
    rule.exclude.clear();
    let filter = RulePathFilter::new(&root, &config, &rule).unwrap();
    let kept = selected_files(
        &root,
        &config,
        &["python".into(), "go".into()],
        &visible,
        &filter,
    );
    assert_eq!(kept.len(), 2);
    let dotnet = selected_files(
        &root,
        &config,
        &["dotnet".into()],
        &[root.join("csharp/Worker.cs")],
        &filter,
    );
    assert_eq!(dotnet.len(), 1);
    config.effects.insert(
        "store".into(),
        EffectKindConfig {
            targets: vec![EffectTargetConfig {
                module: "example.store".into(),
                export: "read_row".into(),
                category: Some("query".into()),
            }],
            ..EffectKindConfig::default()
        },
    );
    let options = Options {
        effects: vec!["store".into()],
        languages: vec!["cobol".into()],
        ..Default::default()
    };
    let error = validate(&options, &config).unwrap_err();
    assert!(error.to_string().contains("unknown options.languages"));
    let options = Options {
        effects: vec!["store".into()],
        languages: vec!["python".into()],
        ..Default::default()
    };
    config.tests.python.packages.clear();
    let error = validate(&options, &config).unwrap_err();
    assert!(error.to_string().contains("configured tests root"));
    config.tests.python.packages = vec!["python".into()];
    let audit = AllowAudit::new(Path::new("."), &config, &rule, None, "allow", 0);
    let options = Options::default();
    assert!(collect(&root, &config, &rule, &options, &audit, None)
        .unwrap()
        .is_empty());
    let options = Options {
        effects: vec!["store".into()],
        languages: vec!["python".into(), "python".into()],
        ..Default::default()
    };
    let error = collect(&root, &config, &rule, &options, &audit, None).unwrap_err();
    assert!(error.to_string().contains("prepared analysis session"));
}

#[test]
fn unknown_language_missing_effect_and_extensionless_path_are_skipped() {
    let mut config = NoMistakesConfig::default();
    config.tests.python.packages = vec!["python".into()];
    assert!(root_entries(&config, "cobol").is_empty());
    config.tests.dotnet.projects.insert(
        "lib".into(),
        DotnetProjectConfig {
            project: "csharp".into(),
            include: Vec::new(),
            exclude: Vec::new(),
            test: false,
        },
    );
    config.effects.insert(
        "store".into(),
        EffectKindConfig {
            targets: vec![EffectTargetConfig {
                module: "example.store".into(),
                export: "read_row".into(),
                category: Some("query".into()),
            }],
            ..EffectKindConfig::default()
        },
    );
    let options = Options {
        effects: vec!["missing".into(), "store".into()],
        ..Default::default()
    };
    let listed = sink_list(&config, &options);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].export, "read_row");
    let root = PathBuf::from("/repo");
    let rule = RuleDef {
        rule: "query-reached-per-item".into(),
        scope: Some(RuleScope::Repository),
        ..RuleDef::default()
    };
    let filter = RulePathFilter::new(&root, &config, &rule).unwrap();
    let files = selected_files(
        &root,
        &config,
        &["cobol".into(), "python".into()],
        &[root.join("python/README"), root.join("python/worker.py")],
        &filter,
    );
    assert_eq!(files.len(), 1);
    assert!(files[0].0.ends_with("worker.py"));
    let dotnet = selected_files(
        &root,
        &config,
        &["dotnet".into()],
        &[root.join("csharp/Worker.cs")],
        &filter,
    );
    assert_eq!(dotnet.len(), 1);
}
