//! Terraform/OpenTofu structural fact collection.
//!
//! Mirrors the Swift fact collector: discover the configured `.tf` files once,
//! parse each with `hcl-rs` in parallel, and build deterministic reverse indexes
//! that the `infra` queries and the canonical graph edges consume. Parsing is
//! purely structural (HCL syntax, never evaluated), so `for_each`/`count` and
//! remote/registry modules are not expanded — a documented heuristic limit.

mod classify;
mod parse;
mod references;

use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::config::v2::schema::TerraformConfig;

/// A fully-qualified Terraform address used as a stable key, e.g.
/// `aws_route53_record.foo`, `data.aws_ami.ubuntu`, `module.network`,
/// `output.url`, `var.region`, `local.name`.
pub(crate) type TfAddr = String;

/// The kind of declared Terraform block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum TfBlockKind {
    Resource,
    Data,
    Module,
    Output,
    Variable,
    Local,
}

/// One declared block (or `locals` entry).
#[derive(Debug, Clone)]
pub(crate) struct TerraformBlock {
    pub kind: TfBlockKind,
    /// Canonical address (see [`TfAddr`]).
    pub addr: TfAddr,
    /// The final name label (`logs`, `network`, `url`, `region`, `name`).
    pub name: String,
    pub file: PathBuf,
    /// For `module` blocks: the resolved local `source` directory, if local.
    pub module_source_dir: Option<PathBuf>,
    /// For `output` blocks: addresses referenced by the `value` expression.
    pub value_refs: Vec<TfAddr>,
}

/// A reference discovered inside an expression.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TerraformRef {
    pub from_file: PathBuf,
    /// The enclosing block's address.
    pub from_addr: TfAddr,
    /// The referenced declarable address.
    pub to_addr: TfAddr,
    /// For `module.<name>.<output>` references, the output name; else `None`.
    pub module_output: Option<String>,
}

/// Per-file Terraform facts.
#[derive(Debug, Clone, Default)]
pub(crate) struct TerraformFileFacts {
    pub path: PathBuf,
    /// The directory grouping this file (its containing module directory).
    pub module_dir: PathBuf,
    pub blocks: Vec<TerraformBlock>,
    pub references: Vec<TerraformRef>,
}

/// The collected, indexed Terraform fact map for one invocation.
#[derive(Debug, Clone, Default)]
pub(crate) struct TerraformFactMap {
    pub skipped_files: Vec<PathBuf>,
    /// Per-file facts, keyed by absolute path.
    pub files: BTreeMap<PathBuf, TerraformFileFacts>,
    /// Address → files that declare it.
    pub declarations: HashMap<TfAddr, BTreeSet<PathBuf>>,
    /// Address → references that point at it (reverse index for `resource-refs`).
    pub refs_to: HashMap<TfAddr, Vec<TerraformRef>>,
    /// Module directory → output names declared in that module.
    pub outputs_by_module: BTreeMap<PathBuf, BTreeSet<String>>,
    /// `module.<name>` address → resolved local source directory.
    pub module_sources: BTreeMap<TfAddr, PathBuf>,
    /// Module directory → the files comprising that module.
    pub files_by_module: HashMap<PathBuf, BTreeSet<PathBuf>>,
}

/// Discover, parse, and index the configured Terraform files. Returns an empty
/// map (doing no work) unless `module_roots` is configured.
pub(crate) fn collect_terraform_facts(
    root: &Path,
    all_files: &[PathBuf],
    config: &TerraformConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> TerraformFactMap {
    if config.module_roots.is_empty() {
        return TerraformFactMap::default();
    }
    // Normalize so the prefix check matches the normalized discovered paths even
    // when `root` contains `..` segments (as test fixture paths do).
    let module_roots: Vec<PathBuf> = config
        .module_roots
        .iter()
        .map(|dir| {
            let dir = dir.trim_end_matches(['/', '\\']);
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(dir),
            ))
        })
        .collect();
    let extensions = config.effective_extensions();

    // Normalize discovered paths too, so `..` segments cannot cause the parent
    // check to miss valid files and so fact-map keys stay canonical. A Terraform
    // module is a single directory, so only include files whose parent is a
    // configured root — nested example/test/child directories are not part of it
    // unless listed separately.
    let tf_files: Vec<PathBuf> = all_files
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .filter(|path| has_extension(path, &extensions))
        .filter(|path| {
            path.parent()
                .is_some_and(|parent| module_roots.iter().any(|root| parent == root))
        })
        .collect();
    let mut file_facts: Vec<TerraformFileFacts> = tf_files
        .par_iter()
        .map(|path| {
            crate::invocation::check_timeout()
                .ok()
                .map(|()| parse_configured_file(path, sources))
        })
        .while_some()
        .flatten()
        .collect();
    file_facts.sort_by(|a, b| a.path.cmp(&b.path));

    let mut facts = build_fact_map(file_facts);
    if let Some(store) = sources {
        facts.skipped_files = tf_files
            .into_iter()
            .filter(|p| store.skipped_source(p))
            .collect();
    }
    facts
}

/// Parse a configured `.tf` file, surfacing a warning when it cannot be parsed so
/// a malformed module file does not silently produce false-empty results.
fn parse_configured_file(
    path: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Option<TerraformFileFacts> {
    let source = match crate::codebase::ts_source::SourceStore::read_prepared_or_open(sources, path)
    {
        Ok(source) => source,
        Err(_) if sources.is_some_and(|store| store.listed(path)) => return None,
        Err(error) => {
            eprintln!(
                "warning: cannot read Terraform file {}: {error}",
                path.display()
            );
            return None;
        }
    };
    let facts = parse::parse_source(&source, path);
    if facts.is_none() {
        eprintln!(
            "warning: failed to parse Terraform file: {}",
            path.display()
        );
    }
    facts
}

fn has_extension(path: &Path, extensions: &[String]) -> bool {
    // `.tf.json` is intentionally excluded: hcl-rs parses HCL native syntax only.
    // Extension comparison is case-insensitive for case-insensitive filesystems.
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    if ext.eq_ignore_ascii_case("json") {
        return false;
    }
    extensions
        .iter()
        .any(|wanted| wanted.eq_ignore_ascii_case(ext))
}

mod index;
use index::build_fact_map;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
