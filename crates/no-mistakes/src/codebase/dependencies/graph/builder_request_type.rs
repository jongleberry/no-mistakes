#[derive(Clone, Copy)]
enum SuppliedFactPolicy {
    FillSparse,
    RequireComplete,
    ScopedExports,
}

pub struct PreparedGraphBuild<'a> {
    pub root: &'a Path,
    pub tsconfig: &'a TsConfig,
    pub tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    pub plan: GraphBuildPlan,
    pub graph_files: &'a GraphFiles,
    pub config_path: Option<&'a Path>,
    pub prepared: &'a PreparedGraphConfig,
    pub facts: Option<&'a dyn TsFactLookup>,
    pub import_resolution_cache: Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
    pub dotnet_facts: Option<&'a crate::codebase::dotnet::DotnetFactMap>,
    pub swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
    pub swift_reverse_seeds: Option<&'a SwiftReverseSeeds>,
    pub visible_paths: Option<&'a crate::codebase::ts_source::VisiblePathSnapshot>,
}
