/// The built-in skipped folder names whose imported source files may join the
/// graph. Bits in `candidate_dir_mask` correspond to these indices.
const ADMITTABLE_SKIP_DIRS: &[&str] = &["build", "coverage", "dist", "fixtures", "target"];

fn admittable_dir_bit(name: &str) -> u8 {
    ADMITTABLE_SKIP_DIRS
        .iter()
        .position(|dir| *dir == name)
        .map_or(0, |index| 1u8 << index)
}

pub(crate) fn compute_candidate_dir_mask(root: &Path, candidates: &[PathBuf]) -> u8 {
    const ALL_BITS: u8 = (1u8 << ADMITTABLE_SKIP_DIRS.len()) - 1;
    let mut mask = 0u8;
    for path in candidates {
        let relative = path.strip_prefix(root).unwrap_or(path);
        for component in relative.components() {
            if let Some(name) = component.as_os_str().to_str() {
                mask |= admittable_dir_bit(name);
            }
        }
        if mask == ALL_BITS {
            break;
        }
    }
    mask
}

pub(crate) fn path_has_admittable_dir(root: &Path, path: &Path, mask: u8) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    mask != 0
        && relative.components().any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| (admittable_dir_bit(name) & mask) != 0)
        })
}

pub(crate) fn specifier_has_admittable_dir(specifier: &str, mask: u8) -> bool {
    mask != 0
        && specifier
            .split(['/', '\\', '?', '#'])
            .any(|segment| (admittable_dir_bit(segment) & mask) != 0)
}

/// Fast negative filter deciding whether an unresolved specifier can possibly
/// resolve to a file in one of the repository's admittable skipped folders.
/// A wrong `true` costs one resolution; a wrong `false` loses an edge.
pub(crate) struct SkippedPreFilter<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir_mask: u8,
    has_paths: bool,
    has_base_url: bool,
    base_url_in_skipped: bool,
}

impl<'a> SkippedPreFilter<'a> {
    pub(crate) fn new(
        root: &'a Path,
        dir_mask: u8,
        tsconfig: &TsConfig,
        catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    ) -> Self {
        let has_paths = !tsconfig.paths.is_empty()
            || catalog.is_some_and(crate::codebase::ts_resolver::TsConfigCatalog::has_path_aliases);
        let has_base_url = tsconfig.base_url.is_some()
            || catalog.is_some_and(crate::codebase::ts_resolver::TsConfigCatalog::has_base_url);
        let base_url_in_skipped = has_base_url
            && (tsconfig
                .base_url
                .as_deref()
                .is_some_and(|dir| path_has_admittable_dir(root, dir, dir_mask))
                || catalog.is_some_and(|catalog| {
                    catalog.any_base_url(|dir| path_has_admittable_dir(root, dir, dir_mask))
                }));
        Self {
            root,
            dir_mask,
            has_paths,
            has_base_url,
            base_url_in_skipped,
        }
    }

    pub(crate) fn may_target_skipped(
        &self,
        specifier: &str,
        importing_file: &Path,
        in_skipped_dir: bool,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> bool {
        if self.dir_mask == 0 {
            return false;
        }
        if specifier.starts_with('#') {
            return true;
        }
        if specifier.starts_with('.') || Path::new(specifier).is_absolute() {
            return in_skipped_dir || specifier_has_admittable_dir(specifier, self.dir_mask);
        }
        if workspace
            .is_some_and(|workspace| workspace.recognizes_specifier_from(specifier, importing_file))
        {
            return true;
        }
        if self.has_paths && ordinary.matches_paths_alias(specifier, importing_file) {
            return true;
        }
        self.has_base_url
            && (self.base_url_in_skipped || specifier_has_admittable_dir(specifier, self.dir_mask))
    }
}

struct SkippedResolver<'a> {
    tsconfig: &'a TsConfig,
    catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    graph_files: &'a GraphFiles,
    ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    prefilter: SkippedPreFilter<'a>,
    resolver: std::sync::OnceLock<crate::codebase::ts_resolver::ProjectImportResolver<'a>>,
}

impl<'a> SkippedResolver<'a> {
    fn new(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let prefilter = SkippedPreFilter::new(
            graph_files.skipped_root(),
            graph_files.candidate_dir_mask(),
            tsconfig,
            catalog,
        );
        Self {
            tsconfig,
            catalog,
            graph_files,
            ordinary_visible,
            session,
            prefilter,
            resolver: std::sync::OnceLock::new(),
        }
    }

    fn resolver(
        &self,
    ) -> (
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &'a GraphFiles,
    ) {
        let tiers = self.graph_files.get_or_init_tiers(self.session);
        let resolver = self.resolver.get_or_init(|| {
            crate::codebase::ts_resolver::ProjectImportResolver::new(
                self.tsconfig,
                self.catalog,
                &tiers.reachable,
                Some(&tiers.cache),
                self.session,
            )
        });
        (resolver, &tiers.reachable)
    }

    fn second_for(
        &self,
        specifier: &str,
        importing_file: &Path,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> Option<(
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &'a GraphFiles,
    )> {
        let in_skipped_dir =
            path_has_admittable_dir(self.prefilter.root, importing_file, self.prefilter.dir_mask);
        self.prefilter
            .may_target_skipped(
                specifier,
                importing_file,
                in_skipped_dir,
                ordinary,
                workspace,
            )
            .then(|| self.resolver())
    }
}
