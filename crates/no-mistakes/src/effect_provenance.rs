use crate::codebase::dependencies::graph::ResolvedCallSite;
use crate::config::v2::schema::{EffectKindConfig, EffectTargetConfig};
use crate::fx::FxHashMap;

/// Index configured provenance once; consumers project the canonical call sites.
pub struct EffectProvenance {
    typed: FxHashMap<String, FxHashMap<String, EffectTargetConfig>>,
    members: FxHashMap<String, FxHashMap<String, FxHashMap<String, EffectTargetConfig>>>,
}

impl EffectProvenance {
    pub fn new(config: &EffectKindConfig, categories: &[String]) -> Self {
        let selected = |category: &Option<String>| {
            categories.is_empty()
                || category
                    .as_ref()
                    .is_some_and(|category| categories.contains(category))
        };
        let mut typed: FxHashMap<String, FxHashMap<String, EffectTargetConfig>> =
            crate::fx::fx_map();
        for target in config
            .typed_executors
            .iter()
            .filter(|target| selected(&target.category))
        {
            typed
                .entry(target.module.clone())
                .or_default()
                .insert(target.export.clone(), target.clone());
        }
        let mut members: FxHashMap<
            String,
            FxHashMap<String, FxHashMap<String, EffectTargetConfig>>,
        > = crate::fx::fx_map();
        for target in config
            .returned_members
            .iter()
            .filter(|target| selected(&target.category))
        {
            members
                .entry(target.module.clone())
                .or_default()
                .entry(target.export.clone())
                .or_default()
                .insert(
                    target.member.clone(),
                    EffectTargetConfig {
                        module: target.module.clone(),
                        export: format!("{}().{}", target.export, target.member),
                        category: target.category.clone(),
                    },
                );
        }
        Self { typed, members }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.typed.is_empty() && self.members.is_empty()
    }

    fn get_typed(&self, module: &str, export: &str) -> Option<&EffectTargetConfig> {
        self.typed.get(module)?.get(export)
    }

    fn get_member(&self, module: &str, export: &str, member: &str) -> Option<&EffectTargetConfig> {
        self.members.get(module)?.get(export)?.get(member)
    }

    pub fn match_site(&self, site: &ResolvedCallSite) -> Option<&EffectTargetConfig> {
        site.typed_from()
            .iter()
            .find_map(|(m, e)| self.get_typed(m, e))
            .or_else(|| {
                site.returned_member_from()
                    .iter()
                    .find_map(|(m, e, member)| self.get_member(m, e, member))
            })
    }

    pub(crate) fn matching_sites<'a>(
        &'a self,
        site: &'a ResolvedCallSite,
    ) -> impl Iterator<Item = &'a EffectTargetConfig> + 'a {
        site.typed_from()
            .iter()
            .filter_map(|(m, e)| self.get_typed(m, e))
            .chain(
                site.returned_member_from()
                    .iter()
                    .filter_map(|(m, e, member)| self.get_member(m, e, member)),
            )
    }
}

pub fn validate(config: &EffectKindConfig, kind: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        config
            .typed_executors
            .iter()
            .all(|target| !target.module.trim().is_empty() && !target.export.trim().is_empty()),
        "effects kind `{kind}` typedExecutors require non-empty module and export"
    );
    anyhow::ensure!(
        config
            .returned_members
            .iter()
            .all(|target| !target.module.trim().is_empty()
                && !target.export.trim().is_empty()
                && !target.member.trim().is_empty()),
        "effects kind `{kind}` returnedMembers require non-empty module, export, and member"
    );
    Ok(())
}
