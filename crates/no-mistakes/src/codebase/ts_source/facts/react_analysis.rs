use super::TsFactContext;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use oxc_ast::ast::Program;
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(crate) mod component;
pub(crate) use no_mistakes_ts_analysis::server_routes_extract::model as server;
pub(crate) mod usages;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientKind {
    Client,
    Factory,
    /// A factory returning the result of calling another factory.
    ForwardedFactory,
    Uncertain,
}

#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerRouteClientBoundaryFacts {
    pub unresolved_route: bool,
    pub unresolved_receivers: Vec<(usize, String)>,
    pub global_mvc_import: bool,
    pub mvc_attribute_lines: Vec<usize>,
    pub has_server_route_shape: bool,
    pub client_call_lines: Vec<usize>,
    /// Module binding, value kind, and whether the value is certainly a client or client factory.
    pub client_exports: Vec<(String, ClientKind, bool)>,
    /// Binding, dependency and resulting kind for factory calls and returned imports.
    pub client_results: Vec<(String, String, ClientKind)>,
    pub required_clients: Vec<(usize, String, String, ClientKind)>,
    pub commonjs_clients: Vec<(String, ClientKind, bool)>,
    pub pending_clients: Vec<(usize, String, ClientKind)>,
    pub disabled: bool,
}

type ComponentExtractor = fn(
    &Path,
    &str,
    &Program<'_>,
    &TsFactContext,
    Option<&oxc_semantic::Scoping>,
) -> Arc<Vec<component::ComponentFacts>>;
type UsageExtractor =
    fn(&Path, &str, &Program<'_>, Option<&oxc_semantic::Semantic<'_>>) -> usages::UsageFileFacts;
type ServerRouteExtractor = fn(&Path, &str, &Program<'_>) -> server::FileFacts;
pub(crate) struct ServerRouteProjectionFiles<'a> {
    pub(crate) route_files: &'a [PathBuf],
    pub(crate) all_files: &'a [PathBuf],
    pub(crate) metadata_apps: &'a [crate::server_routes::next_metadata::MetadataApp],
}

type ServerRouteProjector = fn(
    &Path,
    &TsConfig,
    Option<&TsConfigCatalog>,
    ServerRouteProjectionFiles<'_>,
    &dyn TsFactLookup,
    &AnalysisSession,
) -> crate::server_routes::ProjectReport;
type NestedControlsExtractor =
    fn(&str, &Program<'_>, Option<&oxc_semantic::Semantic<'_>>) -> Box<dyn Any + Send + Sync>;
#[derive(Clone, Copy)]
pub struct BoundaryScope<'a> {
    pub scope: &'a oxc_semantic::Scoping,
    pub loaders: &'a [u32],
    pub non_loaders: &'a [u32],
}

type ServerRouteClientBoundaryExtractor =
    fn(&Path, &str, &Program<'_>, Option<BoundaryScope<'_>>) -> ServerRouteClientBoundaryFacts;

pub(crate) struct Hooks {
    pub(crate) extract_components: ComponentExtractor,
    pub(crate) extract_usages: UsageExtractor,
    pub(crate) extract_server_routes: ServerRouteExtractor,
    pub(crate) project_server_routes: ServerRouteProjector,
    pub(crate) extract_nested_controls: NestedControlsExtractor,
    pub(crate) extract_shared_pending_id: NestedControlsExtractor,
    pub(crate) extract_server_route_client_boundary: ServerRouteClientBoundaryExtractor,
}

static HOOKS: OnceLock<&'static Hooks> = OnceLock::new();

pub(crate) fn register(hooks: &'static Hooks) {
    HOOKS.get_or_init(|| hooks);
}

pub(crate) fn hooks() -> &'static Hooks {
    HOOKS
        .get()
        .copied()
        .expect("React analysis hooks are registered at facade startup")
}

pub(crate) fn boundary_facts(
    path: &Path,
    source: &str,
    program: &Program<'_>,
    scoped: bool,
    ts: &super::TsFileFacts,
    scope: Option<&oxc_semantic::Scoping>,
) -> ServerRouteClientBoundaryFacts {
    let scope = scope.map(|scope| BoundaryScope {
        scope,
        loaders: &ts.namespaces.proven_loader_require_offsets,
        non_loaders: &ts.namespaces.non_loader_require_offsets,
    });
    if scoped {
        return (hooks().extract_server_route_client_boundary)(path, source, program, scope);
    }
    // Another rule may already need this module parsed. Retain only export
    // evidence so a route can use it without widening the reporting scope.
    if ts.exported_bindings.is_empty() && !source.contains("exports") {
        return Default::default();
    }
    let facts = (hooks().extract_server_route_client_boundary)(path, source, program, scope);
    ServerRouteClientBoundaryFacts {
        commonjs_clients: facts.commonjs_clients,
        client_exports: facts.client_exports,
        client_results: facts.client_results,
        ..Default::default()
    }
}
