//! Root selection shared with sibling call-graph rules.
use super::root::{validate_root_options, Root};
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::config::v2::schema::StringOrList;
use anyhow::Result;
use no_mistakes_rule_kernel::config::option_shapes::plain_expectation;
use no_mistakes_rule_kernel::validate_options::{invalid, ConfigPath};
use serde::de::IntoDeserializer;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct RootOptions {
    roots: Vec<Root>,
    exclude_roots: Option<StringOrList>,
}

#[doc(hidden)]
pub struct SharedRoots<'a> {
    pub rule: &'a str,
    pub root: &'a Path,
    /// `forbidden-calls` root selectors; `None` selects every Vitest project.
    pub roots: Option<&'a serde_yaml::Value>,
    pub exclude_roots: Option<&'a StringOrList>,
    pub graph: &'a DepGraph,
    pub vitest: Option<&'a crate::codebase::rules::PreparedVitestProjectCatalog>,
    pub graph_files: &'a [PathBuf],
    pub target_roots: &'a [PathBuf],
}

/// Decode and check root selectors, at configuration load and again when a rule runs.
pub(crate) fn root_options(
    rule: &str,
    roots: Option<&serde_yaml::Value>,
    exclude_roots: Option<&StringOrList>,
) -> Result<RootOptions> {
    let mut mapping = serde_yaml::Mapping::new();
    let default_roots: serde_yaml::Value = serde_yaml::from_str("[{vitest: true}]")?;
    mapping.insert("roots".into(), roots.cloned().unwrap_or(default_roots));
    if let Some(exclude) = exclude_roots {
        mapping.insert("excludeRoots".into(), serde_yaml::to_value(exclude)?);
    }
    let options: RootOptions =
        serde_path_to_error::deserialize(serde_yaml::Value::Mapping(mapping).into_deserializer())
            .map_err(|error| {
            let mut path = ConfigPath::default().key("options");
            for segment in error.path() {
                path = match segment {
                    serde_path_to_error::Segment::Map { key } => path.key(key),
                    serde_path_to_error::Segment::Seq { index } => path.index(*index),
                    serde_path_to_error::Segment::Enum { variant } => path.key(variant),
                    serde_path_to_error::Segment::Unknown => break,
                };
            }
            let detail = plain_expectation(&error.inner().to_string());
            invalid(rule, path, detail)
        })?;
    validate_root_options(rule, &options.roots, options.exclude_roots.as_ref())?;
    Ok(options)
}

type SelectedRoots = (Vec<(PathBuf, NodeId)>, Vec<PathBuf>);

#[doc(hidden)]
pub fn expand_roots(request: SharedRoots<'_>) -> Result<SelectedRoots> {
    let options = root_options(request.rule, request.roots, request.exclude_roots)?;
    super::roots::expand_mapped(
        super::roots::ExpandRequest {
            rule: request.rule,
            allow_sourceless: true,
            root: request.root,
            roots: &options.roots,
            exclude_roots: options.exclude_roots.as_ref(),
            graph: request.graph,
            vitest: request.vitest,
            playwright: None,
            graph_files: request.graph_files,
            target_roots: request.target_roots,
        },
        |_, _| anyhow::bail!("callbackOf requires forbidden-calls"),
        |origin, node| {
            // A function selected on a barrel can resolve into another file.
            let file = origin
                .or_else(|| node.as_file())
                .expect("call roots have a file");
            (file.to_owned(), node)
        },
    )
}

impl SharedRoots<'_> {
    /// Only implicit roots combine runner catalogs. An explicit Vitest selector
    /// must still fail when it matches nothing.
    pub fn with_default_files(self, extra: &[PathBuf]) -> Result<SelectedRoots> {
        if self.roots.is_some() || extra.is_empty() {
            return expand_roots(self);
        }
        let mut files = self
            .vitest
            .map(|catalog| catalog.matching_files(self.root, &[], self.graph_files))
            .transpose()?
            .unwrap_or_default()
            .0;
        files.extend_from_slice(extra);
        files.sort();
        files.dedup();
        let patterns = self
            .exclude_roots
            .map(StringOrList::values)
            .unwrap_or_default();
        let exclude = super::super::path_filter::GlobMatcher::new(
            &patterns,
            &format!("{} excludeRoots", self.rule),
        )?;
        files.retain(|file| !super::root_files::excludes_root(self.root, file, &exclude));
        anyhow::ensure!(
            !files.is_empty(),
            "{}: excludeRoots excluded all configured roots",
            self.rule
        );
        for file in &files {
            super::root_files::reject_parse_error(self.rule, self.graph, self.root, file)?;
        }
        let nodes = self.graph.expand_call_roots(&[
            crate::codebase::dependencies::graph::CallRoot::Files {
                files: files.clone(),
            },
        ]);
        Ok((
            nodes
                .into_iter()
                .map(|node| (node.as_file().expect("file root").to_owned(), node))
                .collect(),
            files,
        ))
    }
}
