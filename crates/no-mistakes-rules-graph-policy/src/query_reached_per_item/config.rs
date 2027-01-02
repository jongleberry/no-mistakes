use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, KnownCallTargetRef, ResolvedCallSite,
};
use no_mistakes_core::config::v2::{schema::EffectKindConfig, NoMistakesConfig};
pub(crate) use no_mistakes_rule_kernel::effect_policy::{
    Allowance, QueryReachedPerItemOptions as Options,
};

/// Index selectors once per family; every occurrence uses the prepared binding.
pub(crate) struct Sinks<'a> {
    config: &'a EffectKindConfig,
    returned: no_mistakes_core::fx::FxHashMap<&'a str, no_mistakes_core::fx::FxHashSet<&'a str>>,
    nodes: no_mistakes_core::fx::FxHashSet<no_mistakes_core::codebase::dependencies::graph::NodeId>,
    targets: no_mistakes_core::fx::FxHashMap<&'a str, no_mistakes_core::fx::FxHashSet<&'a str>>,
    provenance: no_mistakes_core::effect_provenance::EffectProvenance,
}

impl<'a> Sinks<'a> {
    pub(crate) fn new(
        config: &'a EffectKindConfig,
        graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
    ) -> Self {
        let mut targets: no_mistakes_core::fx::FxHashMap<_, no_mistakes_core::fx::FxHashSet<_>> =
            no_mistakes_core::fx::FxHashMap::default();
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
        let mut returned: no_mistakes_core::fx::FxHashMap<_, no_mistakes_core::fx::FxHashSet<_>> =
            no_mistakes_core::fx::FxHashMap::default();
        for target in &config.returned_executors {
            returned
                .entry(target.module.as_str())
                .or_default()
                .insert(target.export.as_str());
        }
        Self {
            provenance: no_mistakes_core::effect_provenance::EffectProvenance::new(config, &[]),
            returned,
            config,
            targets,
            nodes,
        }
    }

    pub(crate) fn effect(&self) -> &'a EffectKindConfig {
        self.config
    }

    pub(crate) fn match_site(&self, site: &ResolvedCallSite) -> Option<bool> {
        if !site.alternatives().is_empty() {
            return site
                .alternatives()
                .iter()
                .try_fold(false, |transaction, alternative| {
                    self.match_site(alternative)
                        .map(|matched| transaction || matched)
                });
        }
        let provenance = self.provenance.match_site(site).map(|_| true);
        let returned = site.returned_from().iter().any(|(module, export)| {
            self.returned
                .get(module.as_ref())
                .is_some_and(|exports| exports.contains(export.as_ref()))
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
        let named = sink(self.config, &site.source_callee).filter(|transaction| {
            !*transaction
                || site.source_callee.contains('.')
                || !site.returned_from().is_empty()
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
                        if let Some(transaction) = sink(self.config, export_path) {
                            return Some(transaction);
                        }
                    }
                    self.targets
                        .get(specifier)
                        .is_some_and(|exports| exports.contains(export_path))
                        .then_some(false)
                        .or_else(|| {
                            alternative_identity
                                .then(|| sink(self.config, export_path))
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

    pub(crate) fn matches_target(&self, specifier: &str, export: &str) -> bool {
        self.targets
            .get(specifier)
            .is_some_and(|exports| exports.contains(export))
    }

    pub(crate) fn contains_node(
        &self,
        node: &no_mistakes_core::codebase::dependencies::graph::NodeId,
    ) -> bool {
        self.nodes.contains(node)
    }
}

pub(crate) fn other_sinks<'a>(
    config: &'a NoMistakesConfig,
    options: &Options,
    kind: &str,
    graph: &DepGraph,
) -> Vec<Sinks<'a>> {
    options
        .effects
        .iter()
        .filter(|other| other.as_str() != kind)
        .map(|other| Sinks::new(&config.effects[other], graph))
        .collect()
}

pub(super) fn sink(config: &EffectKindConfig, name: &str) -> Option<bool> {
    if config
        .transaction_functions
        .iter()
        .any(|value| value == name)
    {
        Some(true)
    } else if config
        .functions
        .iter()
        .chain(config.categories.values().flatten())
        .any(|value| {
            value == name
                || name
                    .rsplit_once('.')
                    .is_some_and(|(_, terminal)| value == terminal)
        })
    {
        Some(false)
    } else {
        None
    }
}
pub(super) fn exempt(config: &EffectKindConfig, name: &str) -> bool {
    config.batch_functions.iter().any(|value| {
        value == name
            || name
                .rsplit_once('.')
                .is_some_and(|(_, terminal)| value == terminal)
    })
}

include!("config_proven.rs");
include!("config_validation.rs");
