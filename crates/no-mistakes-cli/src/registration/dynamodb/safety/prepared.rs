use super::{
    factories, is_dynamodb_source, scans, AnalysisSession, CheckFactMap, NoMistakesConfig, Options,
    RuleDef, SourceStore, RULE_ID,
};
use anyhow::Result;
use no_mistakes_core::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use no_mistakes_core::codebase::rules::path_filter::retain_scoped;
use no_mistakes_core::codebase::rules::selected_rule_files_matching_with_sources;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_dynamodb_engine::{
    facts::{DynamoFileFacts, DynamoLanguage},
    rust::RustSource,
};
use rayon::prelude::*;
use std::sync::Arc;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub(super) struct Application<'a> {
    pub rule: &'a RuleDef,
    pub options: Options,
    pub facts: Vec<Arc<DynamoFileFacts>>,
}

pub(crate) fn language(file: &Path) -> DynamoLanguage {
    if let Some(lang) = no_mistakes_dynamodb_engine::native::language(file) {
        lang
    } else if file.extension().is_some_and(|e| e == "go") {
        DynamoLanguage::Go
    } else if file.extension().is_some_and(|e| e == "py") {
        DynamoLanguage::Python
    } else if file.extension().is_some_and(|e| e == "rs") {
        DynamoLanguage::Rust
    } else {
        DynamoLanguage::TypeScript
    }
}

type Requests = BTreeMap<PathBuf, BTreeMap<Vec<String>, Vec<usize>>>;

pub(super) fn applications<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<Vec<Application<'a>>> {
    let mut apps = Vec::new();
    let mut requests = Requests::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        options.validate()?;
        let wrappers = scans::normalized_wrappers(&options.custom_wrappers);
        let mut selected = selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            files,
            sources,
            |file| is_dynamodb_source(file) && options.allows_language(language(file)),
        )?;
        retain_scoped(
            root,
            RULE_ID,
            &options.include,
            &options.exclude,
            &mut selected,
        )?;
        for path in selected {
            requests
                .entry(path)
                .or_default()
                .entry(wrappers.clone())
                .or_default()
                .push(apps.len());
        }
        apps.push(Application {
            rule,
            options,
            facts: Vec::new(),
        });
    }

    let resolver = factories::resolver(files, session);
    // syn trees stay on the file worker. Only owned projections cross threads.
    let results: Vec<_> = requests.into_par_iter().map(|(file, groups)| {
        let rel = relative_slash_path(root, &file);
        let source = sources.read_source_path(&file).map_err(|_| CheckInputFailure::source(
            &rel, "Could not read source file for DynamoDB analysis. Restore the file and check permissions.",
        ))?;
        let rust = RustSource::new(&rel, &source);
        let mut projections = Vec::new();
        for (wrappers, consumers) in groups {
            let projection = match language(&file) {
                DynamoLanguage::Go => {
                    let tree = sources.go_tree(&file, &source);
                    Ok(no_mistakes_dynamodb_engine::go::extract(
                        &rel,
                        &source,
                        tree.as_ref().map(tree_sitter::Tree::root_node),
                    ))
                }
                lang @ (DynamoLanguage::CSharp | DynamoLanguage::Swift) => {
                    Ok((*sources.cached_native_dynamo(&file, || {
                        no_mistakes_dynamodb_engine::native::extract(lang, &rel, &source)
                    }))
                    .clone())
                }
                DynamoLanguage::Python => {
                    let module = sources.python_module(&file, &source).ok();
                    Ok(no_mistakes_dynamodb_engine::python::extract(
                        &rel,
                        &source,
                        module.as_deref(),
                    ))
                }
                DynamoLanguage::Rust => Ok(rust.facts(&wrappers, || {
                    if let Some(session) = session {
                        session.record_work("dynamodb.rust.parses", 1);
                    }
                })),
                DynamoLanguage::TypeScript => scans::extract_ts_from_facts(root, &file, &rel, &source, &wrappers, facts, &resolver),
            };
            projections.push((consumers, projection));
        }
        Ok::<_, CheckInputFailure>(projections)
    }).collect();
    for result in results {
        match result {
            Ok(projections) => {
                for (consumers, projection) in projections {
                    let projection = Arc::new(projection?);
                    for index in consumers {
                        apps[index].facts.push(Arc::clone(&projection));
                    }
                }
            }
            Err(error) => {
                let Some(session) = session else {
                    return Err(error.into());
                };
                session.record_check_failure(CheckFailure {
                    consumer: RULE_ID.to_owned(),
                    file: error.file,
                    property: error.property,
                    message: error.message,
                });
            }
        }
    }
    Ok(apps)
}
