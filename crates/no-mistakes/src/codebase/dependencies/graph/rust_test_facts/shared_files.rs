//! The files that a package compiles from the folder of another one.
use super::super::{graph_edge_sources, lang_config_from_options, GraphEdgeBuildInputs};
use super::{RustTestFacts, UnreadInclude};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::lang_frontends::{collect_compiled_files, CollectedLangFacts, LangFactMap};
use crate::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The facts of the configured Rust packages.
pub(in super::super) enum RustNames {
    Collected(Arc<CollectedLangFacts>),
    /// Only which package compiles which file.
    Files(Box<LangFactMap>),
}

impl RustNames {
    pub(super) fn facts(&self) -> &LangFactMap {
        match self {
            Self::Collected(facts) => &facts.rust,
            Self::Files(facts) => facts,
        }
    }
}

/// Without a package list, a Cargo plan covers every package. Call this before
/// the test facts are collected, because those take over the parsed files.
pub(in super::super) fn rust_names(
    inputs: &GraphEdgeBuildInputs<'_>,
    session: &AnalysisSession,
) -> Option<RustNames> {
    let plan = inputs.plan;
    let options = inputs.config_options?;
    let config = lang_config_from_options(options);
    let sources = || graph_edge_sources(session, inputs);
    let files = inputs.graph_files.all_shared();
    if plan.collects_language_frontends() {
        if config.rust_packages.is_empty() {
            return None;
        }
        let facts = session.lang_frontend_facts(inputs.root, &files, &config, &sources());
        return Some(RustNames::Collected(facts));
    }
    // A Cargo-only plan has no HTTP edges. Project warnings from the same
    // configured Rust pass that supplies ownership, without adding links.
    if !plan.rust_test_plan {
        return None;
    }
    let sources = sources();
    let mut packages = config.rust_packages;
    let roots = crate::codebase::lang_frontends::configured_roots(inputs.root, &packages);
    // Reuse the source store. This is a prefilter only, never evidence of a mount.
    use no_mistakes_rule_kernel::source_access::reread_source;
    use rayon::prelude::*;
    let web = !roots.is_empty()
        && files.par_iter().any(|path| {
            (path.extension().is_some_and(|ext| ext == "rs") || path.ends_with("Cargo.toml"))
                && roots.iter().any(|root| path.starts_with(root))
                && reread_source(sources.as_ref(), path).is_some_and(|text| {
                    text.contains("rocket") || text.contains("actix") || text.contains("routes!")
                })
        });
    if web {
        let rust = super::super::LangFrontendConfig {
            rust_packages: packages,
            ..Default::default()
        };
        let facts = session.lang_frontend_facts(inputs.root, &files, &rust, &sources);
        inputs
            .route_projection
            .mounts
            .get_or_init(|| super::super::mount_gaps(inputs.root, options, &facts));
        return Some(RustNames::Collected(facts));
    }
    if packages.is_empty() {
        packages.push(".".to_owned());
    }
    Some(RustNames::Files(Box::new(collect_compiled_files(
        inputs.root,
        &files,
        &packages,
        &sources,
    ))))
}

impl RustTestFacts {
    pub(in super::super) fn with_shared_files(mut self, names: Option<&RustNames>) -> Self {
        if let Some(facts) = names.map(RustNames::facts) {
            self.excluded_dirs.clone_from(&facts.rust_exclusions);
            self.unread_includes = facts.unread_includes.clone();
            let borrowed = facts.compiled_by.iter();
            let borrowed =
                borrowed.map(|(file, by)| (file.clone(), by.values().cloned().collect()));
            self.borrowers = borrowed.collect();
        }
        self
    }

    /// The includes that a missing link can come from.
    pub(crate) fn hidden_links(&self) -> impl Iterator<Item = &UnreadInclude> {
        let unread = self.unread_includes.iter();
        unread.filter(|include| include.hides_links)
    }

    /// The packages besides its owner that compile `file`, or that cannot be
    /// proven not to, and each package, the owner included, whose build script
    /// reads it. Each comes with the reason, as the rest of a sentence that
    /// starts with the file name. `covered` says whether the plan already has the
    /// tests of a package whose targets are known to reach `file`; it does not
    /// drop build script readers.
    pub fn other_compilers(
        &self,
        root: &Path,
        file: &Path,
        covered: impl Fn(&Path) -> bool,
    ) -> Vec<(PathBuf, String)> {
        let owners = self.target_owners.files.get(file);
        let borrowers = self.borrowers.get(file).into_iter().flatten();
        let mut found: Vec<_> = borrowers
            .map(|dir| {
                let package = relative_slash_path(root, dir);
                let reason = format!("is also compiled by the package in `{package}`");
                (dir.clone(), reason)
            })
            .collect();
        for include in &self.unread_includes {
            // A lost name is in a file that `borrowers` has.
            let takes = include.names.is_empty() && include.can_take(file);
            if let Some(dir) = include.package.as_ref().filter(|_| takes) {
                let at = relative_slash_path(root, &include.file);
                let reason = format!("may be compiled by `{at}`: {}", include.message());
                found.push((dir.clone(), reason));
            }
        }
        // A plan counts one owner. Of several, it is the one whose folder `file` is in.
        let owner = self.owner(file);
        let reached = |dir: &PathBuf| owners.is_some_and(|owners| owners.contains(dir));
        found.retain(|(dir, _)| owner != Some(dir) && !(reached(dir) && covered(dir)));
        // A traced library test does not cover the output of a build script.
        for dir in self.build_consumers(file) {
            let package = relative_slash_path(root, dir);
            found.push((
                dir.clone(),
                format!("is read by the build script in `{package}`"),
            ));
        }
        found.sort();
        found.dedup();
        found
    }
}
