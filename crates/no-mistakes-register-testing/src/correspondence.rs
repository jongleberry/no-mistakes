mod baseline_audit;
mod files;
mod finding;
mod missing_test;
mod run;
mod subject;

use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes_core::codebase::rules::rule_set::{
    CorrespondenceBaselines, TestCorrespondenceRule,
};
use no_mistakes_core::codebase::rules::selected_rule_files;
use no_mistakes_core::codebase::rules::test_correspondence::profiles;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::config::rules::UnusedAllowPolicies;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_testing::test_correspondence::{
    messages, subjects, Baselines, Check, ClassifiedFinding, Direction, FindingKind, Language,
    Layout, Options, TestLocation, RULE_ID,
};
use no_mistakes_ts_facts::fx::{fx_map, FxHashMap, PathSet};
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

struct CliBaselines(Baselines);

impl CorrespondenceBaselines for CliBaselines {
    fn fail(&mut self) {
        self.0.fail();
    }

    fn unused(&mut self, policies: &UnusedAllowPolicies) -> Vec<RuleFinding> {
        self.0.unused(policies)
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub(super) const RULE: TestCorrespondenceRule = TestCorrespondenceRule {
    new_baselines: || Box::new(CliBaselines(Baselines::default())),
    check: |root, config, graph, all_files, sources, baselines| {
        let baselines = baselines
            .as_any_mut()
            .downcast_mut::<CliBaselines>()
            .expect("test-correspondence baselines must be created by the installed rule set");
        check(root, config, graph, all_files, sources, &mut baselines.0)
    },
};

fn dotnet_project_subjects(graph: &DepGraph) -> FxHashMap<PathBuf, PathBuf> {
    subjects::dotnet_project_subjects(&graph.dotnet_configured_projects, |test| {
        graph
            .dependencies_of_node(&NodeId::file(test))
            .into_iter()
            .flatten()
            .filter(|(_, kind)| **kind == EdgeKind::DotnetProjectDependency)
            .filter_map(|(target, _)| target.as_file())
    })
}

fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    all_files: &[PathBuf],
    sources: Option<&SourceStore>,
    baselines: &mut Baselines,
) -> anyhow::Result<AnalysisDiagnostics> {
    let package_roots: PathSet = all_files
        .iter()
        .filter(|file| file.ends_with("package.json"))
        .filter_map(|file| file.parent().map(Path::to_path_buf))
        .collect();
    let visible = all_files.iter().map(PathBuf::as_path).collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    let dotnet_subjects = dotnet_project_subjects(graph);
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.strict_rule_options()?;
        let layout = Layout::new(&options);
        let language_roots: PathSet =
            profiles::package_roots(options.language, root, config, graph)
                .into_iter()
                .collect();
        if options.language.frontend_layout().is_some() && language_roots.is_empty() {
            anyhow::bail!(
                "test-correspondence language `{}` has no package roots, so it would report nothing; configure `{}` in the tests section of the config",
                options.language.name(),
                options.language.roots_key(),
            );
        }
        let files = selected_rule_files(root, config, rule, all_files)?;
        let inventory = files
            .iter()
            .map(PathBuf::as_path)
            .filter(|file| {
                layout.handles(file)
                    && !(options.language == Language::Rust
                        && (graph.rust_test_facts.explicit_test_helper(file)
                            || graph.rust_test_facts.owner(file).is_some_and(|package| {
                                layout.auxiliary_integration(
                                    file,
                                    package,
                                    graph.rust_test_facts.explicit_test(file),
                                )
                            })))
            })
            .collect();
        let mut analysis = Application {
            root,
            graph,
            layout,
            inventory,
            visible: &visible,
            package_roots: &package_roots,
            language_roots: &language_roots,
            dotnet_subjects: &dotnet_subjects,
        };
        let support: Vec<_> = analysis
            .inventory
            .iter()
            .copied()
            .filter(|file| analysis.is_test_support(file))
            .collect();
        for file in support {
            analysis.inventory.remove(file);
        }
        let raw = analysis.run();
        let audit = options
            .baseline_file
            .as_deref()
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
    Ok(diagnostics)
}

struct Application<'a> {
    root: &'a Path,
    graph: &'a DepGraph,
    layout: Layout<'a>,
    inventory: BTreeSet<&'a Path>,
    visible: &'a BTreeSet<&'a Path>,
    package_roots: &'a PathSet,
    language_roots: &'a PathSet,
    dotnet_subjects: &'a FxHashMap<PathBuf, PathBuf>,
}
