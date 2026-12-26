use super::RULE_ID;
use crate::codebase::dependencies::graph::{GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite};
use crate::config::v2::{schema::EffectKindConfig, NoMistakesConfig};
use crate::fx::FxHashSet;
use anyhow::{bail, Result};
pub(crate) use no_mistakes_rules_quality::query_reached_per_item::{Allowance, Options};

/// Index selectors once per family; every occurrence uses the prepared binding.
pub(in crate::codebase::rules) struct Sinks<'a> {
    config: &'a EffectKindConfig,
    functions: FxHashSet<&'a str>,
    batches: FxHashSet<&'a str>,
    returned: crate::fx::FxHashMap<&'a str, FxHashSet<&'a str>>,
    nodes: FxHashSet<crate::codebase::dependencies::graph::NodeId>,
    targets: crate::fx::FxHashMap<&'a str, FxHashSet<&'a str>>,
    provenance: crate::effect_provenance::EffectProvenance,
}

impl<'a> Sinks<'a> {
    pub(in crate::codebase::rules) fn new(
        config: &'a EffectKindConfig,
        graph: &crate::codebase::dependencies::graph::DepGraph,
    ) -> Self {
        let mut targets: crate::fx::FxHashMap<_, FxHashSet<_>> = crate::fx::FxHashMap::default();
        for target in &config.targets {
            targets
                .entry(target.module.as_str())
                .or_default()
                .insert(target.export.as_str());
        }
        let nodes = config
            .targets
            .iter()
            .flat_map(|target| graph.module_export_nodes(&target.module, &target.export))
            .collect();
        let mut returned: crate::fx::FxHashMap<_, FxHashSet<_>> = crate::fx::FxHashMap::default();
        for target in &config.returned_executors {
            returned
                .entry(target.module.as_str())
                .or_default()
                .insert(target.export.as_str());
        }
        Self {
            provenance: crate::effect_provenance::EffectProvenance::new(config, &[]),
            returned,
            config,
            functions: functions(config).collect(),
            batches: config.batch_functions.iter().map(String::as_str).collect(),
            targets,
            nodes,
        }
    }

    fn named(&self, name: &str) -> Option<bool> {
        classify(self.config, name, |key| self.functions.contains(key))
    }

    pub(super) fn exempt(&self, name: &str) -> bool {
        matches_name(name, |key| self.batches.contains(key))
    }

    pub(in crate::codebase::rules) fn match_site(&self, site: &ResolvedCallSite) -> Option<bool> {
        if !site.alternatives.is_empty() {
            return site
                .alternatives
                .iter()
                .try_fold(false, |transaction, alternative| {
                    self.match_site(alternative)
                        .map(|matched| transaction || matched)
                });
        }
        let provenance = self.provenance.match_site(site).map(|_| true);
        let returned = site.returned_from.iter().any(|(module, export)| {
            self.returned
                .get(module.as_str())
                .is_some_and(|exports| exports.contains(export.as_str()))
        });
        // Keep singleton trusted-provenance policy; alternatives must combine
        // every independently matched leaf before classifying the occurrence.
        let multiple = site.targets().len() > 1;
        // Unknown possibilities add no query evidence, but a known plain
        // export remains selectable without changing singleton precedence.
        let alternative_identity =
            multiple || (!site.targets().is_empty() && site.has_unknown_target());
        if !multiple && (provenance.is_some() || returned) {
            return Some(true);
        }
        let named = self.named(&site.source_callee).filter(|transaction| {
            !*transaction
                || site.source_callee.contains('.')
                || !site.returned_from.is_empty()
                || site.targets().is_empty()
                || site.targets().any(|candidate| {
                    !matches!(
                        candidate.target,
                        KnownCallTargetRef::RepositoryFunction { .. }
                    )
                })
        });
        let resolved = site
            .targets()
            .filter_map(|candidate| match candidate.target {
                KnownCallTargetRef::RepositoryFunction { .. } => candidate
                    .node
                    .is_some_and(|node| self.nodes.contains(node))
                    .then_some(false),
                KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } => {
                    if export_path.contains('.') {
                        if let Some(transaction) = self.named(export_path) {
                            return Some(transaction);
                        }
                    }
                    self.targets
                        .get(specifier)
                        .is_some_and(|exports| exports.contains(export_path))
                        .then_some(false)
                        .or_else(|| {
                            alternative_identity
                                .then(|| self.named(export_path))
                                .flatten()
                        })
                }
                _ => None,
            })
            .reduce(|left, right| left && right);
        if !multiple {
            return named.or(resolved);
        }
        provenance
            .into_iter()
            .chain(returned.then_some(true))
            .chain(named)
            .chain(resolved)
            .reduce(|left, right| left && right)
    }

    pub(in crate::codebase::rules) fn matches_target(&self, specifier: &str, export: &str) -> bool {
        self.targets
            .get(specifier)
            .is_some_and(|exports| exports.contains(export))
    }

    pub(in crate::codebase::rules) fn contains_node(
        &self,
        node: &crate::codebase::dependencies::graph::NodeId,
    ) -> bool {
        self.nodes.contains(node)
    }
}

include!("config_names.rs");
include!("config_validation.rs");
pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        effect_selectors: config
            .effects
            .values()
            .any(|effect| !effect.targets.is_empty()),
        ..Default::default()
    })
}
