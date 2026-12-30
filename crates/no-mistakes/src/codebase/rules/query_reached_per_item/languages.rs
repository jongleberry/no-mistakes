use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::rules::RuleFinding;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::{bail, Result};
pub use no_mistakes_rule_kernel::effect_policy::{known, QueryReachedPerItemOptions as Options};
use std::path::Path;

#[doc(hidden)]
pub fn root_entries(config: &NoMistakesConfig, language: &str) -> Vec<String> {
    match language {
        "python" => config.tests.python.packages.clone(),
        "go" => config.tests.go.modules.clone(),
        "rust" => config.tests.rust.packages.clone(),
        "rails" => config.tests.rails.apps.clone(),
        "php" => config.tests.php.apps.clone(),
        "java" => config.tests.java.packages.clone(),
        "kotlin" => config.tests.kotlin.packages.clone(),
        "elixir" => config.tests.elixir.apps.clone(),
        "dart" => config.tests.dart.packages.clone(),
        "swift" => config.tests.swift.packages.clone(),
        "dotnet" => config
            .tests
            .dotnet
            .projects
            .values()
            .filter(|project| !project.project.trim().is_empty())
            .map(|project| project.project.clone())
            .collect(),
        _ => Vec::new(),
    }
}

#[doc(hidden)]
pub fn collect(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    options: &Options,
    audit: &AllowAudit,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    if options.languages.is_empty() {
        return Ok(Vec::new());
    }
    let Some(session) = session else {
        bail!("query-reached-per-item: options.languages requires a prepared analysis session");
    };
    let dataset = session.dataset(root);
    let visible = dataset.paths_for(root);
    let sources = dataset.sources_for(root);
    (crate::codebase::rules::rule_set::quality()
        .ts_graph
        .query_reached_per_item_languages)(
        root,
        config,
        application,
        options,
        audit,
        &visible,
        &sources,
    )
}
