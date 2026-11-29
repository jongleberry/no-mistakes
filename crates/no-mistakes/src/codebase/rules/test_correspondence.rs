use super::RuleFinding;
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use crate::fx::{fx_map, FxHashMap, PathSet};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod layout;
mod options;
mod subject;
use layout::{Layout, TestLocation};
use options::{Check, Direction, Language, Options};

pub const RULE_ID: &str = "test-correspondence";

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
            Language::TypeScript => {}
        }
    }
    (!applications.is_empty()).then_some(plan)
}

pub(super) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    all_files: &[PathBuf],
) -> Result<AnalysisDiagnostics> {
    let package_roots: PathSet = all_files.iter()
        .filter(|file| file.ends_with("package.json"))
        .filter_map(|file| file.parent().map(Path::to_path_buf))
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.strict_rule_options()?;
        let layout = Layout::new(&options);
        let files = super::selected_rule_files(root, config, rule, all_files)?;
        let inventory = files.iter().map(PathBuf::as_path).filter(|file| {
            layout.handles(file) && !(options.language == Language::Rust
                && graph.rust_test_facts.owner(file).is_some_and(|package| {
                    layout.auxiliary_integration(file, package, graph.rust_test_facts.explicit_test(file))
                }))
        }).collect();
        let analysis = Application { root, graph, layout, inventory, package_roots: &package_roots };
        let findings = analysis.run();
        diagnostics.append(super::file_diagnostics::route_application(config, rule, findings, |_| true)?);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}

struct Application<'a> {
    root: &'a Path,
    graph: &'a DepGraph,
    layout: Layout<'a>,
    inventory: std::collections::BTreeSet<&'a Path>,
    package_roots: &'a PathSet,
}

impl<'a> Application<'a> {
    fn package<'p>(&self, file: &'p Path) -> Option<&'p Path> {
        match self.layout.options.language {
            Language::Rust => self.graph.rust_test_facts.owner(file),
            Language::TypeScript => file.ancestors().find(|ancestor| self.package_roots.contains(*ancestor))
                .or_else(|| file.ancestors().find(|ancestor| *ancestor == self.root)),
        }
    }

    fn run(&self) -> Vec<RuleFinding> {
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
                    findings.push(self.finding(file, 1, "source has no corresponding test", None));
                }
            }
        }
        findings
    }

    fn check_file(
        &self,
        file: &Path,
        tests: &FxHashMap<&Path, TestLocation>,
    ) -> (Vec<PathBuf>, Vec<RuleFinding>) {
        let mut findings = Vec::new();
        if self.layout.options.language == Language::Rust && self.graph.rust_test_facts.failed.contains(file) {
            return (Vec::new(), vec![self.unanalyzable(file, "could not parse Rust test correspondence source")]);
        }
        let mut coverage = Vec::new();
        for test in self.graph.rust_test_facts.inline(file)
            .iter().filter(|test| self.layout.inline_module(&test.name))
        {
            coverage.push(file.to_path_buf());
            if self.layout.options.checks(Check::Subject) && !test.uses_parent {
                findings.push(self.finding(file, test.line, "inline test module must use its parent module", None));
            }
        }
        let Some(test) = tests.get(file) else { return (coverage, findings) };
        let node = NodeId::file(file);
        let attached_to = |node: &NodeId| {
            self.graph.dependents_of_node(node).into_iter().flatten()
                .filter_map(|(parent, kind)| (*kind == EdgeKind::RustMod).then_some(parent))
        };
        let rust_sidecar = self.layout.options.language == Language::Rust && !test.integration;
        let eligible = |source: &&PathBuf| {
            self.inventory.contains(source.as_path()) && !tests.contains_key(source.as_path())
                && self.package(file) == self.package(source)
        };
        let mut expected: Vec<_> = test.expected.iter().filter(eligible).filter(|source| {
            !rust_sidecar || attached_to(&node).any(|parent| {
                parent.as_file() == Some(source)
                    || attached_to(&NodeId::file(source)).any(|source_parent| source_parent == parent)
            })
        }).collect();
        if expected.is_empty() {
            expected.extend(test.attached_sources.iter().filter(eligible)
                .filter(|source| attached_to(&node).any(|parent| parent.as_file() == Some(source))));
        }
        coverage.extend(expected.iter().map(|source| (*source).clone()));
        if expected.is_empty() && !test.integration && self.layout.options.checks(Check::Location)
            && self.layout.options.direction != Direction::SourceToTest
        {
            findings.push(self.finding(file, 1, "test has no corresponding source in its expected location", None));
        }
        if self.layout.options.checks(Check::Subject) {
            self.check_subject(file, &node, test, &expected, &mut findings);
        }
        (coverage, findings)
    }

    fn unanalyzable(&self, file: &Path, message: &str) -> RuleFinding {
        let mut finding = self.finding(file, 1, message, None);
        finding.target = Some("unanalyzable".to_owned());
        finding
    }

    fn finding(&self, file: &Path, line: usize, message: &str, target: Option<&Path>) -> RuleFinding {
        let file = relative_slash_path(self.root, file);
        RuleFinding {
            rule: RULE_ID.to_owned(),
            message: format!("{file}: {message}"),
            file, line,
            import: None,
            target: target.map(|target| relative_slash_path(self.root, target)),
            causes: Vec::new(),
        }
    }
}
