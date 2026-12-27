use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;

pub const UNRESOLVED_REGISTER: &str = "Cannot resolve Fastify register prefix";
pub const UNRESOLVED_RECEIVER: &str = "Cannot resolve Fastify plugin receiver";
pub const UNRESOLVED_ROUTE: &str = "Cannot resolve Fastify route method or URL";

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Framework {
    ApiServer,
    Bun,
    Express,
    Fastify,
    Hono,
    KoaPathMatch,
    KoaRouter,
    Nestjs,
    Heuristic,
    Remix,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Binding {
    pub framework: Framework,
    pub prefixes: Vec<String>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RouteSite {
    pub file: PathBuf,
    pub line: usize,
    pub binding: String,
    pub method: String,
    pub raw_path: String,
    pub path: String,
    pub query_params: Vec<String>,
    pub framework: Framework,
    pub implicit_head: bool,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MountSite {
    pub parent: String,
    pub child: String,
    pub prefix: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ImportBinding {
    pub local: String,
    pub imported: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct CommonJsMount {
    pub parent: String,
    pub prefix: Option<String>,
    pub source: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct PluginMount {
    pub bound: bool,
    pub imported: String,
    pub wrapper_key: String,
    pub wrapper: Option<PluginScope>,
    pub loader: Autoload,
    pub parent: String,
    pub source: String,
    pub prefix: Option<String>,
    pub outer: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct RegisterCallback {
    pub parent: String,
    pub child: String,
    pub prefix: Option<String>,
    pub line: usize,
    pub routes: Vec<RouteSite>,
    pub object_routes: Vec<RouteSite>,
    pub diagnostics: Vec<(usize, String)>,
    pub nested: Vec<RegisterCallback>,
    pub loads: std::ops::Range<usize>,
}

#[derive(Debug, Default, Clone)]
pub struct FileFacts {
    pub mounted_receivers: std::collections::HashSet<String>,
    pub plugin_wrappers: HashMap<String, (String, String)>,
    pub plugin_scopes: HashMap<String, PluginScope>,
    /// Written names for provisional Fastify receivers on ordinary routes.
    pub route_parameters: HashMap<String, String>,
    pub plugin_functions: HashMap<String, String>,
    pub plugin_stars: Vec<String>,
    pub plugin_mounts: Vec<PluginMount>,
    pub plugin_routes: Vec<(String, usize, Option<RouteSite>)>,
    pub register_callbacks: Vec<RegisterCallback>,
    pub plugin_scope: PluginScope,
    pub plugin_enabled: HashMap<Option<String>, Option<bool>>,
    pub plugin_name: Option<String>,
    pub plugin_assignments: HashMap<String, HashMap<String, Option<String>>>,
    pub plugin_receiver: Option<String>,
    pub plugin_prefixes: HashMap<String, Option<String>>,
    pub autoloads: Vec<Autoload>,
    pub express_paths: Vec<(String, RouteSite)>,
    pub express_mounts: HashMap<usize, ExpressMount>,
    pub express_factories: HashMap<String, ExpressFactory>,
    pub commonjs_export: Option<String>,
    pub commonjs_middleware: bool,
    /// A present but empty list means forwarding to a dynamic target.
    pub commonjs_forwards: Option<Vec<String>>,
    pub commonjs_mounts: Vec<CommonJsMount>,
    pub evidence_only: bool,
    pub reexports: HashMap<String, (String, String)>,
    pub route_bindings: std::collections::HashSet<String>,
    pub route_mounts: HashMap<String, Vec<(usize, usize)>>,
    pub hono_mount_lines: HashMap<usize, usize>,
    pub hono_exports: HashMap<String, HonoExport>,
    pub hono_imports: Vec<HonoImport>,
    pub bindings: HashMap<String, Binding>,
    pub exports: HashMap<String, String>,
    pub imports: Vec<ImportBinding>,
    pub routes: Vec<RouteSite>,
    pub client_calls: Vec<String>,
    pub mounts: Vec<MountSite>,
    pub diagnostics: Vec<(usize, String)>,
}

#[derive(Debug, Default, Clone)]
pub struct ExpressFactory {
    pub returned: Option<String>,
    pub routers: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ExpressMount {
    pub line: usize,
    pub factory: bool,
    pub imported_prefix: Option<String>,
}

#[derive(Debug, Clone)]
pub enum HonoExport {
    PathBuilder(Option<String>),
    Handler,
    Path(String),
}

#[derive(Debug, Clone, Copy)]
pub enum HonoArgument {
    Value,
    VerbCall,
    UseCall,
}

/// A first argument from another module may select a path or register a
/// handler. Keep dependent calls together until the graph resolves the import.
#[derive(Debug, Clone)]
pub struct HonoImport {
    pub member: Option<String>,
    pub local: String,
    pub prefix: String,
    pub previous: Option<usize>,
    pub fallback: Option<String>,
    pub select_only: bool,
    pub argument: HonoArgument,
    pub sites: Vec<RouteSite>,
}

impl FileFacts {
    pub(super) fn record_mount(
        &mut self,
        parent: &str,
        child: String,
        prefix: &str,
        route_line: Option<usize>,
    ) {
        if let Some(line) = route_line {
            self.route_mounts
                .entry(parent.to_owned())
                .or_default()
                .push((self.mounts.len(), line));
        }
        self.mounts.push(MountSite {
            parent: parent.to_owned(),
            child,
            prefix: Some(prefix.to_owned()),
        });
    }
}

mod autoload;
pub use autoload::{Autoload, DirectoryOptions, PluginScope};
