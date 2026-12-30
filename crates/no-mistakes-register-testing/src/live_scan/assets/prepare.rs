use super::super::{config::Options, enumerators::scan_of, provenance::scan_origin};
use super::{
    contains, is_glob, scan_base, uses_node_glob_syntax, AssetPaths, Path, RepoPath,
    ResolvedCallSite,
};
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;

impl AssetPaths<'_> {
    pub(in super::super) fn prepare<'a>(
        &self,
        sites: impl Iterator<Item = &'a ResolvedCallSite>,
        facts: &dyn TsFactLookup,
        options: &Options,
    ) {
        let mut bases = std::collections::BTreeSet::new();
        for site in sites {
            if scan_of(site, &options.enumerators).is_none() {
                continue;
            }
            let Some(origin) = facts
                .get_ts_facts(&site.file)
                .and_then(|ts| scan_origin(ts, site))
            else {
                continue;
            };
            let glob = is_glob(site);
            for atom in origin.atoms() {
                if let Some(base) = scan_base(
                    atom,
                    self.root,
                    &site.file,
                    glob,
                    glob && uses_node_glob_syntax(site),
                ) {
                    if options
                        .runtime_assets
                        .iter()
                        .any(|asset| contains(&asset.root, &base))
                    {
                        bases.insert(base);
                    }
                }
            }
        }
        if bases.is_empty() {
            return;
        }
        let Some(root) = self
            .canonical_root
            .get_or_init(|| self.root.canonicalize().ok())
        else {
            return;
        };
        // Only the distinct asset roots need synchronization. Keep the full
        // call-site scan outside this lock and canonicalize each base once.
        let mut resolved = self.resolved.lock().expect("asset path cache");
        for base in bases {
            if resolved.contains_key(&base) {
                continue;
            }
            let real = RepoPath::resolve_native_path(root, &base)
                .canonicalize()
                .ok()
                .and_then(|path| path.strip_prefix(root).ok().map(Path::to_owned));
            resolved.insert(base, real);
        }
    }
}
