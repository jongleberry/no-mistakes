use super::RuleFinding;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use crate::fx::{fx_map, FxHashMap, PathSet};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod baseline_audit;
pub(super) use no_mistakes_rules_testing::test_correspondence::Baselines;
mod profiles;
mod subject;
use no_mistakes_rules_testing::test_correspondence::{
    messages, Check, ClassifiedFinding, Direction, FindingKind, Language, Layout, Options,
    TestLocation,
};
pub use no_mistakes_rules_testing::test_correspondence::RULE_ID;

pub(super) fn validate(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<Options>()?.validate()
}

pub(super) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let mut plan = GraphBuildPlan::default();
    let applications = config.rule_applications(RULE_ID);
    for application in &applications {
        let Ok(options) = application.strict_rule_options::<Options>() else { continue };
        match options.language {
            Language::Rust => plan.rust_test_facts = true,
            Language::TypeScript if options.checks(Check::Subject) => {
                plan.include(GraphBuildPlan::imports_and_workspace());
            }
            Language::Csharp => plan.dotnet = true,
            _ if !options.checks(Check::Subject) => {}
            Language::Swift => plan.swift = true,
            _ => {
                plan.language_frontends = true;
                plan.correspondence_frontends = true;
            }
        }
    }
    (!applications.is_empty()).then_some(plan)
}

pub(super) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    baselines: &mut Baselines,
) -> Result<AnalysisDiagnostics> {
    let package_roots: PathSet = all_files.iter()
        .filter(|file| file.ends_with("package.json"))
        .filter_map(|file| file.parent().map(Path::to_path_buf))
        .collect();
    let visible = all_files.iter().map(PathBuf::as_path).collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    let dotnet_subjects = profiles::dotnet_project_subjects(graph);
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.strict_rule_options()?;
        let layout = Layout::new(&options);
        let language_roots: PathSet = profiles::package_roots(options.language, root, config, graph).into_iter().collect();
        if options.language.frontend_layout().is_some() && language_roots.is_empty() {
            anyhow::bail!(
                "test-correspondence language `{}` has no package roots, so it would report nothing; configure `{}` in the tests section of the config (docs/rules/test-correspondence.md)",
                options.language.name(),
                options.language.roots_key(),
            );
        }
        let files = super::selected_rule_files(root, config, rule, all_files)?;
        let inventory = files.iter().map(PathBuf::as_path).filter(|file| {
            layout.handles(file) && !(options.language == Language::Rust && (
                graph.rust_test_facts.explicit_test_helper(file)
                || graph.rust_test_facts.owner(file).is_some_and(|package| {
                    layout.auxiliary_integration(file, package, graph.rust_test_facts.explicit_test(file))
                })
            ))
        }).collect();
        let mut analysis = Application { root, graph, layout, inventory, visible: &visible, package_roots: &package_roots, language_roots: &language_roots, dotnet_subjects: &dotnet_subjects };
        let support: Vec<_> = analysis.inventory.iter().copied().filter(|file| analysis.is_test_support(file)).collect();
        for file in support {
            analysis.inventory.remove(file);
        }
        let raw = analysis.run();
        let audit = options.baseline_file.as_deref()
            .map(|path| (path, baseline_audit::classify(&analysis, &raw)));
        let mut routed = messages::route_classified_with_policy(
            config.effective_rule_analysis(rule)?.unanalyzable,
            rule.message.as_deref(),
            raw,
        );
        if let Some((path, audit)) = audit {
            let policy = config.effective_unused_allow_policy(rule);
            baselines.apply(root, sources, (path, policy), audit, all_files, &mut routed)?;
        }
        diagnostics.append(routed.into_diagnostics());
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}

struct Application<'a> {
    root: &'a Path,
    graph: &'a DepGraph,
    layout: Layout<'a>,
    inventory: std::collections::BTreeSet<&'a Path>,
    visible: &'a std::collections::BTreeSet<&'a Path>,
    package_roots: &'a PathSet,
    language_roots: &'a PathSet,
    dotnet_subjects: &'a FxHashMap<PathBuf, PathBuf>,
}

impl<'a> Application<'a> {
    fn package<'p>(&'p self, file: &'p Path) -> Option<&'p Path> {
        match self.layout.options.language {
            Language::Rust => self.graph.rust_test_facts.owner(file),
            Language::TypeScript => file.ancestors().find(|ancestor| self.package_roots.contains(*ancestor))
                .or_else(|| file.ancestors().find(|ancestor| *ancestor == self.root)),
            Language::Go => file.ancestors()
                .find(|ancestor| self.language_roots.contains(*ancestor) || self.visible.contains(ancestor.join("go.mod").as_path()))
                .filter(|ancestor| self.language_roots.contains(*ancestor)),
            _ => file.ancestors().find(|ancestor| self.language_roots.contains(*ancestor)),
        }
    }

    fn run(&self) -> Vec<ClassifiedFinding> {
        let tests: FxHashMap<&Path, TestLocation> = self.inventory.iter()
            .filter_map(|&file| Some((file, self.test_location(file, self.package(file)?)?)))
            .collect();
        let subjects: Vec<_> = self.inventory.iter().copied().collect::<Vec<_>>()
            .par_iter().map(|&file| self.check_file(file, &tests)).collect();
        let mut covered = fx_map::<PathBuf, ()>();
        let mut findings = Vec::new();
        for (coverage, file_findings) in subjects {
            covered.extend(coverage.into_iter().map(|source| (source, ())));
            findings.extend(file_findings);
        }
        if self.layout.options.checks(Check::Location)
            && self.layout.options.direction != Direction::TestToSource
        {
            for &file in &self.inventory {
                if !tests.contains_key(file) && !covered.contains_key(file) && self.package(file).is_some()
                    && !self.graph.rust_test_facts.failed.contains(file) {
                    findings.push(self.finding(file, 1, FindingKind::SourceLocation, messages::SOURCE_LOCATION, None));
                }
            }
        }
        if self.layout.options.language == Language::Rust {
            for manifest in &self.graph.rust_test_facts.failed_manifests {
                if manifest.parent().is_some_and(|dir| self.inventory.iter().any(|file| file.starts_with(dir))) {
                    findings.push(self.unanalyzable(manifest, FindingKind::ManifestParseFailure, messages::MANIFEST_PARSE_FAILURE));
                }
            }
        }
        findings
    }

    fn check_file(
        &self,
        file: &Path,
        tests: &FxHashMap<&Path, TestLocation>,
    ) -> (Vec<PathBuf>, Vec<ClassifiedFinding>) {
        let mut findings = Vec::new();
        if self.layout.options.language == Language::Rust && self.graph.rust_test_facts.failed.contains(file) {
            return (Vec::new(), vec![self.unanalyzable(file, FindingKind::SourceParseFailure, messages::SOURCE_PARSE_FAILURE)]);
        }
        let test_location = tests.get(file);
        let mut coverage = Vec::new();
        for test in self.graph.rust_test_facts.inline(file)
            .iter().filter(|test| {
                !test_location.is_some_and(|location| location.integration)
                    && self.layout.inline_module(&test.name)
            })
        {
            coverage.push(file.to_path_buf());
            if self.layout.options.checks(Check::Subject) && !test.uses_parent {
                findings.push(self.finding(file, test.line, FindingKind::InlineSubject, messages::INLINE_SUBJECT, None));
            }
        }
        let Some(test) = test_location else { return (coverage, findings) };
        let node = NodeId::file(file);
        let expected = self.expected_sources(file, &node, test, tests);
        coverage.extend(expected.iter().map(|source| source.to_path_buf()));
        if expected.is_empty() && !test.integration && self.layout.options.checks(Check::Location)
            && self.layout.options.direction != Direction::SourceToTest
        {
            findings.push(self.finding(file, 1, FindingKind::TestLocation, messages::TEST_LOCATION, None));
        }
        if self.layout.options.checks(Check::Subject) {
            self.check_subject(file, &node, test, &expected, &mut findings);
        }
        (coverage, findings)
    }
}

mod python_sources;
pub(crate) use python_sources::python_source_directories;
