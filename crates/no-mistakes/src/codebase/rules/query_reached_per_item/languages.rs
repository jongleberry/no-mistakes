use super::config::Options;
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::rules::RuleFinding;

use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::{bail, Result};
use rayon::prelude::*;
use std::path::Path;

mod selection;
#[cfg(test)]
mod tests;
pub(super) use no_mistakes_rules_quality::query_reached_per_item::known;
use no_mistakes_rules_quality::query_reached_per_item::{
    empty_roots, project, project_go_directory, Ctx, Sink, LANGUAGES,
};

const PROVEN_MESSAGE: &str = "per-item call reaches a configured effect sink; batch the helper, merge the lookup, or add a justified suppression";

pub(super) fn root_entries(config: &NoMistakesConfig, language: &str) -> Vec<String> {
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

pub(super) fn collect(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    options: &Options,
    audit: &AllowAudit,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    let languages = deduped(&options.languages);
    if languages.is_empty() {
        return Ok(Vec::new());
    }
    let Some(session) = session else {
        bail!("query-reached-per-item: options.languages requires a prepared analysis session");
    };
    let policy = config.effective_rule_analysis(application)?;
    let sinks = sink_list(config, options);
    let message = application.with_message(PROVEN_MESSAGE.to_owned());
    let ctx = Ctx {
        sinks: &sinks,
        message: &message,
        rule_message: application.message.as_deref(),
        unanalyzable: policy.unanalyzable,
        allow: &options.allow,
        usage: Some(&audit.usage),
    };
    let dataset = session.dataset(root);
    let visible = dataset.paths_for(root);
    let sources = dataset.sources_for(root);
    let filter = RulePathFilter::new(root, config, application)?;
    let selection = selection::rooted_files(root, config, &languages, &visible)?;
    let files = selection::filtered(&selection.selected, &filter);
    let read = |path: &Path| {
        let file = crate::codebase::ts_source::relative_slash_path(root, path);
        // Both projectors route unavailable sources through options.unanalyzable.
        // ast-grep-ignore: no-discarded-source-read
        let text = sources.read_path(path).ok();
        (file, text)
    };
    let mut directories = std::collections::BTreeMap::<_, Vec<_>>::new();
    // The rule filter limits findings, but Go package names remain visible
    // across all siblings in each selected directory.
    for (path, extension) in &selection.selected {
        if *extension == "go" {
            let emit = filter.is_match(path);
            directories
                .entry(path.parent())
                .or_default()
                .push((path, emit));
        }
    }
    let mut findings: Vec<_> = files
        .par_iter()
        .filter(|(_, extension)| *extension != "go")
        .flat_map_iter(|(path, extension)| {
            let (file, text) = read(path);
            project(&file, text.as_deref(), extension, &ctx)
        })
        .collect();
    let go: Vec<_> = directories
        .into_par_iter()
        .filter(|(_, paths)| paths.iter().any(|(_, emit)| *emit))
        .flat_map_iter(|(_, paths)| {
            let inputs: Vec<_> = paths
                .into_iter()
                .map(|(path, emit)| {
                    let (file, source) = read(path);
                    (file, source, emit)
                })
                .collect();
            project_go_directory(&inputs, &ctx)
        })
        .collect();
    findings.extend(go);
    findings.extend(empty_roots::unmatched(&languages, &selection.rooted, &ctx));
    findings.sort();
    Ok(findings)
}

fn deduped(languages: &[String]) -> Vec<String> {
    let mut selected = Vec::new();
    for language in languages {
        if !selected.contains(language) {
            selected.push(language.clone());
        }
    }
    selected
}

fn sink_list(config: &NoMistakesConfig, options: &Options) -> Vec<Sink> {
    let mut sinks = Vec::new();
    for kind in &options.effects {
        let Some(effect) = config.effects.get(kind) else {
            continue;
        };
        for target in &effect.targets {
            sinks.push(Sink {
                kind: kind.clone(),
                module: target.module.clone(),
                export: target.export.clone(),
            });
        }
    }
    sinks
}
