use crate::codebase::ts_source::facts::sql_relations;
use crate::codebase::ts_source::{json_key_uses::JsonKeyUseIndex, FixtureReadIndex};
use globset::GlobSet;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[derive(Debug, Clone, Default)]
pub struct TsFactContext {
    pub checkout_methods: Arc<[String]>,
    pub factory_end_groups: Arc<[Arc<[String]>]>,
    pub(crate) literal_targets:
        Arc<HashMap<PathBuf, crate::codebase::ts_source::facts::literal_sets::Targets>>,
    pub value_flow_exclude: Arc<std::collections::BTreeSet<PathBuf>>,
    /// The files a `staticCallProperties` query names; only they pay for it.
    pub static_call_files: Arc<std::collections::BTreeSet<PathBuf>>,
    /// The files `sqlRelations` queries name, with the tags each one trusts.
    pub sql_relation_targets: Arc<sql_relations::SqlRelationTargets>,
    pub root: PathBuf,
    pub backend_route_extractors: Vec<BackendRouteExtractor>,
    pub queue_factory_specifier: Option<String>,
    pub queue_factory_function: Option<String>,
    pub queue_factory_glob: Option<GlobSet>,
    pub queue_project_factory_names: Vec<String>,
    pub queue_factory_roles: crate::config::v2::schema::QueueFactoryRoles,
    pub http_prefixes: Vec<String>,
    pub(crate) http_client_helpers: Arc<Vec<crate::fetch::helpers::HttpClientHelper>>,
    pub effect_functions: HashMap<String, Option<String>>,
    /// Only diff inputs need semantic import-use comparison for Vitest.
    pub(crate) vitest_diff_files: Arc<crate::fx::PathSet>,
    pub visible_files: Option<Arc<crate::fx::PathSet>>,
    // Per-file contexts override the root and queue settings but use the same compiled suites.
    pub(crate) server_route_filter: Option<Arc<ServerRouteFactFilter>>,
    pub trpc_router_glob: Option<GlobSet>,
    pub fixture_reads: Option<Arc<FixtureReadIndex>>,
    #[doc(hidden)]
    pub(crate) injected_require: bool,
    #[doc(hidden)]
    pub json_key_uses: Option<Arc<JsonKeyUseIndex>>,
}

#[derive(Debug, Clone)]
pub struct BackendRouteExtractor {
    pub register_object: String,
    pub pattern: String,
    pub glob: GlobSet,
}

#[derive(Debug, Clone, Default)]
pub struct BackendRouteFact {
    pub register_object: String,
    pub route: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallOwnerFact {
    pub call_offset: u32,
    pub caller: String,
    pub caller_offset: u32,
    pub direct: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectCallFact {
    /// Source byte identifying the canonical effect occurrence.
    pub offset: u32,
    pub line: usize,
    pub callee: String,
    pub category: Option<String>,
    pub caller: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RscEnvironmentFact {
    Server,
    Client,
    Unknown,
}

impl TsFactContext {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            ..Self::default()
        }
    }

    pub fn set_server_route_filter(
        &mut self,
        glob: GlobSet,
        test_filter: Option<crate::codebase::testing_analysis::test_filter::TestFileFilter>,
    ) {
        self.server_route_filter = Some(Arc::new(ServerRouteFactFilter::new(glob, test_filter)));
    }

    pub fn add_backend_route_extractor(
        &mut self,
        register_object: String,
        pattern: String,
        glob: GlobSet,
    ) {
        if self.backend_route_extractors.iter().any(|extractor| {
            extractor.register_object == register_object && extractor.pattern == pattern
        }) {
            return;
        }
        self.backend_route_extractors.push(BackendRouteExtractor {
            register_object,
            pattern,
            glob,
        });
    }

    pub fn include(&mut self, other: Self) {
        for extractor in other.backend_route_extractors {
            self.add_backend_route_extractor(
                extractor.register_object,
                extractor.pattern,
                extractor.glob,
            );
        }
        self.queue_factory_specifier = self
            .queue_factory_specifier
            .take()
            .or(other.queue_factory_specifier);
        self.queue_factory_function = self
            .queue_factory_function
            .take()
            .or(other.queue_factory_function);
        self.queue_factory_glob = self.queue_factory_glob.take().or(other.queue_factory_glob);
        self.queue_project_factory_names
            .extend(other.queue_project_factory_names);
        self.queue_project_factory_names.sort();
        self.queue_project_factory_names.dedup();
        // Config load already rejects conflicting roles, so a merge error keeps the first plan.
        let merged = self.queue_factory_roles.merge(&other.queue_factory_roles);
        debug_assert!(
            merged.is_ok(),
            "conflicting queue factory roles: {merged:?}"
        );
        sql_relations::merge_targets(self, &other.static_call_files, &other.sql_relation_targets);
        if self.http_client_helpers.is_empty() {
            self.http_client_helpers = other.http_client_helpers;
        }
        self.http_prefixes.extend(other.http_prefixes);
        self.http_prefixes.sort();
        self.http_prefixes.dedup();
        self.effect_functions.extend(other.effect_functions);
        self.server_route_filter = self
            .server_route_filter
            .take()
            .or(other.server_route_filter);
        self.trpc_router_glob = self.trpc_router_glob.take().or(other.trpc_router_glob);
        self.fixture_reads = self.fixture_reads.take().or(other.fixture_reads);
        if !other.vitest_diff_files.is_empty() {
            Arc::make_mut(&mut self.vitest_diff_files)
                .extend(other.vitest_diff_files.iter().cloned());
        }
        self.injected_require |= other.injected_require;
        self.json_key_uses = self.json_key_uses.take().or(other.json_key_uses);
        let mut visible = self
            .visible_files
            .take()
            .map(|files| files.iter().cloned().collect::<crate::fx::PathSet>())
            .unwrap_or_default();
        if let Some(other_visible) = other.visible_files {
            visible.extend(other_visible.iter().cloned());
        }
        if !visible.is_empty() {
            self.visible_files = Some(Arc::new(visible));
        }
    }

    pub fn matches_server_route(&self, path: &Path) -> bool {
        self.server_route_filter
            .as_ref()
            .is_none_or(|filter| filter.is_match(&self.root, path))
    }

    pub fn matches_queue_factory(&self, path: &Path) -> bool {
        self.queue_factory_glob
            .as_ref()
            .map(|glob| self.matches_glob(path, glob))
            .unwrap_or(true)
    }

    pub fn matches_trpc_router(&self, path: &Path) -> bool {
        self.trpc_router_glob
            .as_ref()
            .is_some_and(|glob| self.matches_glob(path, glob))
    }

    pub fn matches_glob(&self, path: &Path, glob: &GlobSet) -> bool {
        path.strip_prefix(&self.root)
            .map(|rel| glob.is_match(rel))
            .unwrap_or(false)
    }
}

include!("domain_visible.rs");
