use super::wrangler;
use crate::integration_tests::types::VitestSetupDependency;
use std::path::PathBuf;

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct WorkersPoolInputs {
    pub(super) main: Option<VitestSetupDependency>,
    pub(super) wrangler_config: Option<WorkersWranglerConfig>,
    pub(super) wrangler_env: Option<WorkersWranglerEnv>,
    pub(super) extra: Vec<VitestSetupDependency>,
    pub(super) gated_dynamic: Vec<VitestSetupDependency>,
}

#[derive(Clone)]
pub(super) struct StaticWranglerConfig {
    pub(super) abs_path: PathBuf,
    pub(super) dep: VitestSetupDependency,
    pub(super) fallback_dep: VitestSetupDependency,
}

#[derive(Clone)]
pub(in crate::integration_tests::test_config) enum WorkersWranglerConfig {
    Static(Box<StaticWranglerConfig>),
    Dynamic(Box<VitestSetupDependency>),
}

#[derive(Clone)]
pub(in crate::integration_tests::test_config) enum WorkersWranglerEnv {
    Static(String),
    Dynamic(Box<VitestSetupDependency>),
}

impl WorkersPoolInputs {
    pub(in crate::integration_tests::test_config) fn merge_over(
        inherited: Option<Self>,
        local: Option<Self>,
    ) -> Option<Self> {
        match (inherited, local) {
            (None, local) => local,
            (inherited, None) => inherited,
            (Some(base), Some(over)) => {
                let mut extra = base.extra;
                extra.extend(over.extra);
                let mut gated_dynamic = base.gated_dynamic;
                gated_dynamic.extend(over.gated_dynamic);
                Some(Self {
                    main: over.main.or(base.main),
                    wrangler_config: over.wrangler_config.or(base.wrangler_config),
                    wrangler_env: over.wrangler_env.or(base.wrangler_env),
                    extra,
                    gated_dynamic,
                })
            }
        }
    }

    pub(in crate::integration_tests::test_config) fn into_dependencies(
        self,
        is_workers_pool: bool,
    ) -> Vec<VitestSetupDependency> {
        let has_explicit_main = self
            .main
            .as_ref()
            .is_some_and(|dep| dep.specifier.is_some());
        let mut out = Vec::new();
        if let Some(main) = self.main {
            out.push(main);
        }
        match self.wrangler_config {
            Some(WorkersWranglerConfig::Static(cfg)) => {
                let StaticWranglerConfig {
                    abs_path,
                    dep,
                    fallback_dep,
                } = *cfg;
                out.extend(wrangler::materialize(
                    &abs_path,
                    dep,
                    fallback_dep,
                    self.wrangler_env,
                    has_explicit_main,
                ));
            }
            Some(WorkersWranglerConfig::Dynamic(dep)) => out.push(*dep),
            None => {}
        }
        out.extend(self.extra);
        if is_workers_pool {
            out.extend(self.gated_dynamic);
        }
        out
    }
}

#[derive(Default, Clone)]
pub(in crate::integration_tests::test_config) struct WorkersPluginInputs {
    pub(super) deps: Vec<VitestSetupDependency>,
    pub(super) gated_dynamic: Vec<VitestSetupDependency>,
}

impl WorkersPluginInputs {
    pub(in crate::integration_tests::test_config) fn combine(
        left: Option<Self>,
        right: Option<Self>,
    ) -> Option<Self> {
        match (left, right) {
            (None, right) => right,
            (left, None) => left,
            (Some(mut base), Some(over)) => {
                base.deps.extend(over.deps);
                base.gated_dynamic.extend(over.gated_dynamic);
                Some(base)
            }
        }
    }

    pub(in crate::integration_tests::test_config) fn into_dependencies(
        self,
        is_workers_pool: bool,
    ) -> Vec<VitestSetupDependency> {
        let mut out = self.deps;
        if is_workers_pool {
            out.extend(self.gated_dynamic);
        }
        out
    }
}
