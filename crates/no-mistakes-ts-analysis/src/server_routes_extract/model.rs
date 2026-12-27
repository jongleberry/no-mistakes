use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;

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
    pub prefix: String,
    pub source: String,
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
    pub register_omissions: Vec<usize>,
    pub register_callbacks: Vec<RegisterCallback>,
    pub plugin_scope: PluginScope,
    pub plugin_enabled: HashMap<Option<String>, Option<bool>>,
    pub plugin_name: Option<String>,
    pub plugin_assignments: HashMap<String, HashMap<String, Option<String>>>,
    pub plugin_receiver: Option<String>,
    pub plugin_prefixes: HashMap<String, Option<String>>,
    pub autoloads: Vec<Autoload>,
    pub commonjs_export: Option<String>,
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

#[derive(Debug, Clone)]
pub struct Autoload {
    pub parent: String,
    pub line: usize,
    pub dir: Option<PathBuf>,
    pub options: Option<DirectoryOptions>,
}

#[derive(Debug, Clone)]
pub struct DirectoryOptions {
    pub prefix: Option<String>,
    pub outer: String,
    pub encapsulate: bool,
    pub append: bool,
    pub directories: bool,
    pub params: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PluginScope {
    #[default]
    Encapsulated,
    Parent,
    Unknown,
}

impl Autoload {
    pub fn mount_under(&mut self, child: &str, parent: &str, prefix: Option<&str>) {
        if self.parent != child {
            return;
        }
        self.parent = parent.to_owned();
        if let (Some(path), Some(opts)) = (prefix, &mut self.options) {
            opts.outer = super::normalize::join_paths_for_matching(path, &opts.outer);
        } else {
            self.options = None;
        }
    }
}
