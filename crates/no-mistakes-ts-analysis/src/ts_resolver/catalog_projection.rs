#[derive(PartialEq, Eq)]
struct ResolutionProjection<'a> {
    module_suffixes: Option<&'a [String]>,
    paths: &'a [(String, Vec<String>)],
    paths_dir: Option<&'a PathBuf>,
    base_url: Option<&'a PathBuf>,
    module_resolution: Option<&'a str>,
    custom_conditions: &'a [String],
    possible_custom_conditions: &'a [String],
    module: Option<&'a str>,
    possible_bundler: Option<PossibleBundler>,
    resolves_json: bool,
    verbatim: bool,
}

impl TsConfigCatalog {
    /// Compare the resolver inputs selected for every importer in `files`.
    /// Config ownership details that do not alter module resolution (the
    /// config directory without aliases, extends identity, and include/exclude
    /// matchers) are intentionally outside this projection.
    pub fn resolution_projection_equivalent(&self, other: &Self, files: &[PathBuf]) -> bool {
        files.iter().all(|file| {
            self.resolution_projection_at(self.selection(file))
                == other.resolution_projection_at(other.selection(file))
        })
    }

    /// Compare which config owns every file. Ambient `declare module` classes
    /// belong to a project, not to a resolver: two configs can resolve imports
    /// identically and still see different declarations through `include`,
    /// `files`, `types` or `typeRoots`.
    pub fn ownership_equivalent(&self, other: &Self, files: &[PathBuf]) -> bool {
        let owner = |catalog: &Self, file: &Path| {
            catalog
                .silent_selection(file)
                .map(|index| catalog.configs[index].path.clone())
        };
        files
            .iter()
            .all(|file| owner(self, file) == owner(other, file))
    }

    fn resolution_projection_at(
        &self,
        selection: Option<usize>,
    ) -> ResolutionProjection<'_> {
        let (
            config,
            module_resolution,
            custom_conditions,
            possible_custom_conditions,
            module,
            verbatim,
        ) = selection.map_or(
            (&self.empty, None, &[][..], &[][..], None, false),
            |index| {
                let selected = &self.configs[index];
                (
                    &selected.config,
                    selected.resolution_mode(),
                    selected.custom_conditions.as_slice(),
                    selected.possible_custom_conditions.as_slice(),
                    selected.module.as_deref(),
                    selected.verbatim_module_syntax,
                )
            },
        );
        ResolutionProjection {
            module_suffixes: selection.and_then(|i| self.configs[i].module_suffixes.as_deref()),
            paths: &config.paths,
            paths_dir: (!config.paths.is_empty()).then_some(&config.paths_dir),
            base_url: config.base_url.as_ref(),
            module_resolution,
            custom_conditions,
            possible_custom_conditions,
            module,
            possible_bundler: selection.and_then(|i| self.configs[i].possible_bundler),
            resolves_json: selection.is_some_and(|index| self.configs[index].resolves_json),
            verbatim,
        }
    }

}
