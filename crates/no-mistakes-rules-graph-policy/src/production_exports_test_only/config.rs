use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::ts_resolver::{is_within, normalize_path};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_core::fx::FxHashSet;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    production_roots: Vec<String>,
    test_globs: Vec<String>,
    test_helper_roots: Vec<String>,
    ignore_exports_used_in_file: bool,
    platform_consumed_exports: Vec<PlatformConsumedExports>,
    generated_modules: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PlatformConsumedExports {
    file: String,
    exports: Vec<String>,
}

pub(crate) struct Selection {
    pub(super) ignore_exports_used_in_file: bool,
    root: PathBuf,
    production_roots: Vec<PathBuf>,
    tests: GlobMatcher,
    generated_modules: FxHashSet<String>,
    helpers: Vec<PathBuf>,
    platform_exports: std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<String>>,
}

impl Selection {
    pub(super) fn new(root: &Path, application: &RuleDef) -> Result<Self> {
        Self::from_options(root, application.try_rule_options()?)
    }

    pub(crate) fn from_options(root: &Path, options: Options) -> Result<Self> {
        if options.production_roots.is_empty() {
            bail!("{RULE_ID}: options.productionRoots must contain at least one configured production root");
        }
        if options.test_globs.is_empty() && options.test_helper_roots.is_empty() {
            bail!("{RULE_ID}: configure options.testGlobs or options.testHelperRoots to classify test consumers");
        }
        if options
            .test_globs
            .iter()
            .any(|value| value.trim().is_empty())
        {
            bail!("{RULE_ID}: options.testGlobs must not contain empty strings");
        }
        for value in options
            .production_roots
            .iter()
            .chain(&options.test_helper_roots)
        {
            if value.trim().is_empty() {
                bail!("{RULE_ID}: configured roots must not be empty strings");
            }
        }
        if options
            .generated_modules
            .iter()
            .any(|name| name.trim().is_empty())
        {
            bail!("{RULE_ID}: options.generatedModules must contain nonempty module specifiers");
        }
        let mut platform_exports =
            std::collections::BTreeMap::<_, std::collections::BTreeSet<_>>::new();
        for entry in options.platform_consumed_exports {
            if entry.file.trim().is_empty() || Path::new(&entry.file).has_root() {
                bail!("{RULE_ID}: options.platformConsumedExports file must be a nonempty root-relative file path");
            }
            let file = normalize_path(&no_mistakes_core::config::resolve(
                root,
                Path::new(&entry.file),
            ));
            if !is_within(&file, root) {
                bail!("{RULE_ID}: options.platformConsumedExports file must stay within the root");
            }
            if entry.exports.is_empty() || entry.exports.iter().any(|name| name.trim().is_empty()) {
                bail!("{RULE_ID}: options.platformConsumedExports exports must contain nonempty export names");
            }
            platform_exports
                .entry(file)
                .or_default()
                .extend(entry.exports);
        }
        Ok(Self {
            platform_exports,
            generated_modules: options.generated_modules.into_iter().collect(),
            ignore_exports_used_in_file: options.ignore_exports_used_in_file,
            root: root.to_path_buf(),
            production_roots: roots(root, options.production_roots),
            tests: GlobMatcher::new(&options.test_globs, &format!("{RULE_ID} options.testGlobs"))?,
            helpers: roots(root, options.test_helper_roots),
        })
    }

    pub(super) fn platform_consumed_exports(&self, graph: &DepGraph) -> FxHashSet<NodeId> {
        let mut consumed: FxHashSet<_> = self
            .platform_exports
            .iter()
            .flat_map(|(file, names)| {
                names
                    .iter()
                    .map(move |name| NodeId::symbol(file, name.as_str()))
            })
            .collect();
        let mut queue: std::collections::VecDeque<_> = consumed.iter().cloned().collect();
        while let Some(node) = queue.pop_front() {
            for (target, kind) in graph.dependencies_of_node(&node).into_iter().flatten() {
                if matches!(
                    kind,
                    EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
                ) && consumed.insert(target.clone())
                {
                    queue.push_back(target.clone());
                }
            }
        }
        consumed
    }

    pub(super) fn platform_exports(
        &self,
    ) -> &std::collections::BTreeMap<PathBuf, std::collections::BTreeSet<String>> {
        &self.platform_exports
    }

    pub(super) fn gap_reason<'a>(
        &self,
        module: Option<&String>,
        reason: &'a str,
    ) -> std::borrow::Cow<'a, str> {
        if let Some(name) = module.filter(|name| self.generated_modules.contains(*name)) {
            return format!("declared generated module `{name}` did not resolve. Generate it before running check so its exports can be analyzed").into();
        }
        reason.into()
    }

    pub(super) fn production(&self, file: &Path) -> bool {
        self.production_roots
            .iter()
            .any(|root| file.starts_with(root))
            && !self.test(file)
    }

    pub(super) fn test(&self, file: &Path) -> bool {
        self.helpers.iter().any(|root| file.starts_with(root))
            || self.tests.is_match(&relative_slash_path(&self.root, file))
    }
}

fn roots(root: &Path, values: Vec<String>) -> Vec<PathBuf> {
    values
        .into_iter()
        .map(|value| normalize_path(&no_mistakes_core::config::resolve(root, Path::new(&value))))
        .collect()
}
