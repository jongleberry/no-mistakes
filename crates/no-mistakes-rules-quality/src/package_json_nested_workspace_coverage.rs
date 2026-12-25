use anyhow::Result;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
mod comparison;
mod unparsed;
mod workspace;
use comparison::{check_manifest, CheckContext};
pub use unparsed::{unparsed_findings, UnparsedManifest};
pub use workspace::normalize_entry;

pub trait WorkspaceInputs {
    fn entries(&self, path: &Path) -> Vec<String>;
    fn line(&self, path: &Path) -> usize;
    /// The line of one `workspaces` entry, given in its normalized form.
    fn entry_line(&self, path: &Path, entry: &str) -> usize;
    fn matching_dependencies(
        &self,
        manifest: &Manifest,
        prefixes: &[String],
        fields: &[&str],
    ) -> BTreeSet<String>;
}

pub const RULE_ID: &str = "package-json-nested-workspace-coverage";

const DEFAULT_DEPENDENCY_FIELDS: &[&str] =
    &["dependencies", "devDependencies", "optionalDependencies"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub roots: Vec<String>,
    pub dependency_name_prefixes: Vec<String>,
    pub dependency_fields: Vec<String>,
}

#[derive(Clone)]
pub struct Manifest {
    pub path: PathBuf,
    pub dir: PathBuf,
    pub name: Option<String>,
}

pub(super) fn dependency_fields(configured: &[String]) -> Vec<&str> {
    if configured.is_empty() {
        DEFAULT_DEPENDENCY_FIELDS.to_vec()
    } else {
        configured.iter().map(String::as_str).collect()
    }
}

pub fn evaluate(
    root: &Path,
    opts: &Options,
    manifests: &[Manifest],
    sources: &dyn WorkspaceInputs,
) -> Result<Vec<RuleFinding>> {
    let roots = root_globs(&opts.roots)?;
    let roots: Vec<_> = manifests
        .iter()
        .filter(|manifest| roots.is_match(relative_slash_path(root, &manifest.dir)))
        .cloned()
        .collect();
    if roots.is_empty() {
        return Ok(Vec::new());
    }
    let by_name = manifests
        .iter()
        .filter_map(|manifest| manifest.name.as_ref().map(|name| (name.clone(), manifest)))
        .fold(
            BTreeMap::<String, Vec<&Manifest>>::new(),
            |mut map, (name, manifest)| {
                map.entry(name).or_default().push(manifest);
                map
            },
        );
    let fields = dependency_fields(&opts.dependency_fields);
    let context = CheckContext {
        root,
        opts,
        manifests,
        by_name: &by_name,
        fields: &fields,
        sources,
    };
    let mut findings = Vec::new();
    for manifest in roots {
        check_manifest(&context, &manifest, &mut findings)?;
    }
    no_mistakes_rule_kernel::finding::sort_by_file_and_message(&mut findings);
    Ok(findings)
}

fn root_globs(roots: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for root in roots {
        builder.add(
            GlobBuilder::new(&no_mistakes_rule_kernel::paths::normalize_glob(root))
                .literal_separator(true)
                .build()?,
        );
    }
    Ok(builder.build()?)
}

#[cfg(test)]
mod workspace_tests;
