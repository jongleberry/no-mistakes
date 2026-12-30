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

#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerRouteClientBoundaryFacts {
    pub unresolved_route: bool,
    pub unresolved_receivers: Vec<(usize, String)>,
    pub global_mvc_import: bool,
    pub mvc_attribute_lines: Vec<usize>,
    pub has_server_route_shape: bool,
    pub client_call_lines: Vec<usize>,
    pub default_client: Option<bool>,
    pub pending_clients: Vec<(usize, String)>,
    pub disabled: bool,
}

type ComponentExtractor = fn(
    &Path,
    &str,
    &Program<'_>,
    &TsFactContext,
    Option<&oxc_semantic::Scoping>,
) -> Arc<Vec<component::ComponentFacts>>;
type UsageExtractor = fn(&Path, &str, &Program<'_>) -> usages::UsageFileFacts;
type ServerRouteExtractor = fn(&Path, &str, &Program<'_>) -> server::FileFacts;
type ServerRouteProjector = fn(
    &Path,
    &TsConfig,
    Option<&TsConfigCatalog>,
    &[PathBuf],
    &dyn TsFactLookup,
    &AnalysisSession,
) -> crate::server_routes::ProjectReport;
type NestedControlsExtractor =
    fn(&str, &Program<'_>, Option<&oxc_semantic::Semantic<'_>>) -> Box<dyn Any + Send + Sync>;
type ServerRouteClientBoundaryExtractor =
    fn(&Path, &str, &Program<'_>) -> ServerRouteClientBoundaryFacts;

pub(crate) struct Hooks {
    pub(crate) extract_components: ComponentExtractor,
    pub(crate) extract_usages: UsageExtractor,
    pub(crate) extract_server_routes: ServerRouteExtractor,
    pub(crate) project_server_routes: ServerRouteProjector,
    pub(crate) extract_nested_controls: NestedControlsExtractor,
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
