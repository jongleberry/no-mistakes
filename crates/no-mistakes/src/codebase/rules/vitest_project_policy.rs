use super::rule_set::{IncompleteFailure, PolicySourceAccess};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::VITEST_PROJECT_POLICY as RULE_ID;
use oxc_ast::ast::Program;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use crate::codebase::testing_analysis::vitest_policy::Diagnostics;

struct SourceStoreParser<'a> {
    sources: &'a SourceStore,
    programs: crate::ast::ParsedProgramCache,
}

impl PolicySourceAccess for SourceStoreParser<'_> {
    fn read_lossy(&self, path: &Path) -> Option<Arc<str>> {
        // `lexical_policy::Reader` turns `None` into an opaque module (`IncompleteFailure`).
        // ast-grep-ignore: no-discarded-source-read
        self.sources.read_source_path(path).ok()
    }

    fn read_strict(&self, path: &Path) -> Option<Arc<str>> {
        // `declared::check` turns `None` into an `IncompleteFailure` for the file.
        // ast-grep-ignore: no-discarded-source-read
        self.sources.read_path(path).ok()
    }

    fn with_parsed_program_raw(
        &self,
        path: &Path,
        source: Arc<str>,
        f: &mut dyn FnMut(&Program<'_>, &str),
    ) -> bool {
        let text = source.clone();
        crate::codebase::analysis_session::package_mode::with_commonjs_package_mode(
            self.sources,
            path,
            &text,
            || {
                self.programs
                    .with_program(path, source, |p, s| f(p, s))
                    .is_ok()
            },
        )
    }
}

fn to_check_failure(failure: IncompleteFailure) -> CheckFailure {
    CheckFailure {
        consumer: failure.consumer,
        file: failure.file,
        property: failure.property,
        message: failure.message,
    }
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Diagnostics> {
    let hooks = &super::rule_set::testing().vitest_project_policy;
    crate::ast::with_request_parse_cache(|| {
        let normalized_root = crate::codebase::ts_source::normalize_discovery_path(root);
        let root = normalized_root.as_path();
        let parser = SourceStoreParser {
            sources,
            programs: crate::ast::current_request_parse_cache().unwrap_or_default(),
        };
        let mut output = Diagnostics::default();
        for rule in config.rule_applications(RULE_ID) {
            let opts: no_mistakes_testing_engine::vitest_project_policy::Options =
                rule.try_rule_options()?;
            opts.validate()?;
            let path = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(&opts.config),
            ));
            let (selected, _) = super::selected_rule_files_with_roots(
                root,
                config,
                rule,
                std::slice::from_ref(&path),
            )?;
            let path_filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
            if !selected.contains(&path) || !path_filter.is_match(&path) {
                continue;
            }
            let allowed = opts.source_paths(root, &path, files)?;
            let declaration_paths = allowed
                .iter()
                .filter(|path| path_filter.is_match(path))
                .cloned()
                .collect::<Vec<_>>();
            let mut application = (hooks.evaluate_application)(
                root,
                rule,
                &path,
                allowed,
                &declaration_paths,
                &parser,
            )?;
            application.incomplete.retain(|failure| {
                !failure.file.as_ref().is_some_and(|file| {
                    no_mistakes_rule_kernel::source_access::reread_source(
                        sources,
                        &crate::config::resolve(root, file),
                    )
                    .is_some_and(|source| {
                        crate::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
                    })
                })
            });
            if !defer_suppression {
                super::suppress_rule_findings_with_sources(
                    root,
                    &mut application.findings,
                    sources,
                );
            }
            if let Some(message) = &rule.message {
                for finding in &mut application.findings {
                    finding.message =
                        with_message(Some(message), std::mem::take(&mut finding.message));
                }
            }
            for (failure, files) in application.analysis_gaps {
                output
                    .analysis_gaps
                    .entry(to_check_failure(failure))
                    .or_default()
                    .extend(files);
            }
            output.findings.extend(application.findings);
            output
                .incomplete
                .extend(application.incomplete.into_iter().map(to_check_failure));
        }
        super::sort_findings(&mut output.findings);
        output.incomplete.sort();
        output.incomplete.dedup();
        Ok(output)
    })
}

pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let output = diagnostics_with_files_and_sources(root, config, files, sources, false)?;
    if let Some(failure) = output
        .incomplete
        .into_iter()
        .find(|failure| failure.property.as_deref() == Some("declared"))
    {
        return Err(crate::codebase::check_outcome::CheckInputFailure {
            file: failure.file,
            property: failure.property,
            message: failure.message,
        }
        .into());
    }
    Ok(output.findings)
}

#[doc(hidden)]
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, files, check_with_files_and_sources)
}
