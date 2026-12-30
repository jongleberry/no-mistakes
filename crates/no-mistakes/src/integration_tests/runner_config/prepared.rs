use super::{
    cache::{collect_analyses, with_request_program, with_unresolved_vitest_projects},
    ParsedRunnerConfigs, PreparedIntegrationRunnerConfigs, ProjectResult, RunnerConfigFileFacts,
    RunnerConfigSpec,
};
use crate::codebase::check_outcome::CheckInputFailure;
use crate::config::v2::schema::{NoMistakesConfig, StringOrList, TestProjectPolicy};
use crate::integration_tests::project_config::{self, ConfigProjectInput};
use crate::integration_tests::{analysis, types::Framework};
use anyhow::Result;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

mod deadline_root;
mod errors;
mod json;
mod missing;
mod roots;
mod setup;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod sharing_tests;
mod specs;
mod written;
use specs::add_framework_specs;

pub use roots::{configured_runner_config_dirs, configured_runner_config_dirs_from_visible};
#[doc(hidden)]
pub use setup::prepare_dynamic_configs;
pub use setup::prepare_runner_configs_with_deadline_evidence;
pub(crate) use setup::{
    prepare, prepare_vitest_configs_with_catalog, prepare_with_catalog_and_sources,
};

/// Prepare configured runner files with the request's importer-scoped
/// TypeScript catalog and source store.
#[doc(hidden)]
pub fn prepare_runner_configs_with_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    tsconfig_catalog: std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
) -> PreparedIntegrationRunnerConfigs {
    prepare_with_catalog_and_sources(root, config, visible_paths, tsconfig_catalog, sources)
}

impl PreparedIntegrationRunnerConfigs {
    pub(crate) fn parse_program(
        &self,
        path: &Path,
        program: &oxc_ast::ast::Program<'_>,
        source: &str,
    ) -> Option<RunnerConfigFileFacts> {
        let path = crate::codebase::ts_resolver::normalize_path(path);
        let specs = self
            .specs
            .iter()
            .filter(|spec| spec.path == path)
            .collect::<Vec<_>>();
        if specs.is_empty() {
            return None;
        }
        let vitest_patterns = if specs.iter().any(|spec| spec.framework == Framework::Vitest) {
            written::patterns(program, source)
        } else {
            Default::default()
        };
        let resolver = self.scoped_resolver();
        let ((results, mut analyses), unresolved_vitest) = with_unresolved_vitest_projects(|| {
            collect_analyses(|| {
                specs
                    .into_iter()
                    .map(|spec| {
                        let mapped = project_config::mapped_directory(
                            &self.root,
                            spec.framework,
                            &path,
                            &self.vitest_directories,
                        );
                        let projects = project_config::load_config_projects_from_program(
                            ConfigProjectInput {
                                root: &self.root,
                                framework: spec.framework,
                                raw: &spec.raw,
                                path: &path,
                                source,
                                config_dir: mapped
                                    .as_deref()
                                    .or_else(|| path.parent())
                                    .unwrap_or(&self.root),
                                resolver: &resolver,
                            },
                            program,
                            Some(&self.visible_files),
                            project_config::DirectoryPolicy::Strict,
                            mapped.as_deref(),
                        )
                        .map_err(CheckInputFailure::from_error);
                        ProjectResult {
                            framework: spec.framework,
                            raw: spec.raw.clone(),
                            deadline_error: deadline_root::evidence_error(
                                spec.framework,
                                &path,
                                program,
                                &projects,
                            ),
                            projects,
                        }
                    })
                    .collect()
            })
        });
        analyses.insert(
            path.clone(),
            analysis::analyze_program(&path, program, source),
        );
        Some(RunnerConfigFileFacts {
            unavailable: false,
            results,
            analyses,
            has_config_export: Self::has_config_export(program),
            vitest_patterns,
            unresolved_vitest,
        })
    }

    fn has_config_export(program: &oxc_ast::ast::Program<'_>) -> bool {
        use oxc_ast::ast::{AssignmentTarget, Expression, Statement};
        program.body.iter().any(|statement| match statement {
            Statement::ExportDefaultDeclaration(_) => true,
            Statement::ExpressionStatement(statement) => {
                let Expression::AssignmentExpression(assignment) = &statement.expression else {
                    return false;
                };
                let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
                    return false;
                };
                member.property.name == "exports"
                    && crate::ast::expression_path(&member.object)
                        .as_deref()
                        .is_some_and(|parts| parts == ["module"])
            }
            _ => false,
        })
    }

    fn read_source(&self, path: &Path) -> Result<std::sync::Arc<str>> {
        match &self.sources {
            Some(sources) => sources
                .read_path(path)
                .map_err(|error| anyhow::anyhow!("reading {}: {}", path.display(), error)),
            None => super::cache::read_request_source(path),
        }
    }

    #[doc(hidden)]
    pub fn parse_all(&self) -> Result<ParsedRunnerConfigs> {
        self.with_request_cache(None, || self.parse_all_inner()).0
    }

    fn parse_all_inner(&self) -> Result<ParsedRunnerConfigs> {
        let mut parsed = ParsedRunnerConfigs::default();
        let mut seen = HashSet::new();
        for spec in &self.specs {
            if !seen.insert(spec.path.clone()) {
                continue;
            }
            if !self.visible_files.contains(&spec.path) {
                anyhow::bail!(
                    "{} config does not exist: {}",
                    spec.framework.as_str(),
                    spec.path.display()
                );
            }
            let source = self.read_source(&spec.path).map_err(|error| {
                anyhow::anyhow!(
                    "{} config does not exist or could not be read: {}: {}",
                    spec.framework.as_str(),
                    spec.path.display(),
                    error
                )
            })?;
            let facts = if spec.path.extension().and_then(|value| value.to_str()) == Some("json") {
                self.parse_json(&spec.path, &source)
            } else {
                with_request_program(&spec.path, &source, |program, source| {
                    self.parse_program(&spec.path, program, source)
                        .expect("runner config path was prepared")
                })?
            };
            parsed.analyses.extend(facts.analyses.clone());
            parsed.files.insert(spec.path.clone(), facts);
        }
        Ok(parsed)
    }
}
