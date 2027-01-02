use serde::Serialize;
use std::fmt;
use std::path::PathBuf;

pub use crate::codebase::ts_source::facts::react_analysis::server::Framework;

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerRoute {
    pub file: String,
    pub line: usize,
    pub method: String,
    pub route: String,
    pub raw_path: String,
    pub query_params: Vec<String>,
    pub framework: Framework,
    #[doc(hidden)]
    #[serde(skip)]
    pub matching_paths: Vec<String>,
    #[doc(hidden)]
    #[serde(skip)]
    pub implicit_head: bool,
}

impl ServerRoute {
    pub(crate) fn has_affixed_parameter(&self, path: &str) -> bool {
        (self.framework == Framework::TanstackStart && path.contains('<'))
            || path.split('/').any(|part| {
                !(part.contains('<') && part.contains('>'))
                    && crate::codebase::ts_routes::matcher::is_dynamic_definition_segment(part)
            })
    }

    pub(crate) fn is_project_http_pattern(&self, path: &str) -> bool {
        self.has_affixed_parameter(path)
    }

    pub(crate) fn serves_head_for_get(&self) -> bool {
        self.implicit_head
            || matches!(
                self.framework,
                Framework::Express
                    | Framework::Fastify
                    | Framework::Hono
                    | Framework::KoaRouter
                    | Framework::Nestjs
                    | Framework::Bun
                    | Framework::Nextjs
                    | Framework::TanstackStart
            )
    }
    pub(crate) fn matching_sources(&self) -> impl Iterator<Item = &str> {
        let reported = self
            .matching_paths
            .is_empty()
            .then_some(self.raw_path.as_str());
        self.matching_paths
            .iter()
            .map(String::as_str)
            .chain(reported)
    }

    pub(crate) fn client_matching_patterns(&self) -> impl Iterator<Item = String> + use<'_> {
        self.matching_sources().map(|path| {
            let pattern = super::normalize::normalize_route_for_matching(path);
            match (has_terminal_param_regex(&pattern), pattern.rsplit_once('/')) {
                (true, Some((prefix, _))) => format!("{prefix}/*"),
                _ => pattern,
            }
        })
    }

    pub(super) fn merge_matching_paths(&mut self, other: &mut Self) -> bool {
        if self.file != other.file
            || self.line != other.line
            || self.method != other.method
            || self.route != other.route
            || self.raw_path != other.raw_path
            || self.query_params != other.query_params
            || self.framework != other.framework
        {
            return false;
        }
        self.implicit_head |= other.implicit_head;
        if self.matching_paths.is_empty() && other.matching_paths.is_empty() {
            return true;
        }
        if self.matching_paths.is_empty() {
            self.matching_paths.push(self.raw_path.clone());
        }
        self.matching_paths
            .extend(other.matching_sources().map(str::to_string));
        self.matching_paths.sort_unstable();
        self.matching_paths.dedup();
        true
    }
}

fn has_terminal_param_regex(pattern: &str) -> bool {
    pattern.rsplit('/').next().is_some_and(|segment| {
        segment.starts_with(':') && segment.contains('{') && segment.ends_with('}')
    })
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeKind {
    /// Route definition file -> normalized HTTP route virtual node.
    ServerRoute,
    /// Static client route reference -> normalized HTTP route virtual node.
    ClientCall,
}

impl fmt::Display for EdgeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EdgeKind::ServerRoute => f.write_str("server-route"),
            EdgeKind::ClientCall => f.write_str("client-call"),
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: EdgeKind,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<HttpCallSite>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncertain: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
pub struct HttpCallSite {
    pub line: usize,
    pub method: String,
    pub path: String,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RelationshipNode {
    File(PathBuf),
    Route(String),
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RelationshipEdge {
    pub from: RelationshipNode,
    pub to: RelationshipNode,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub severity: Severity,
    pub file: String,
    pub line: usize,
    pub message: String,
    /// Retain the loader location when selecting an affected plugin file.
    #[serde(skip)]
    pub affected_files: std::collections::BTreeSet<String>,
}

impl Diagnostic {
    pub(crate) const UNKNOWN_AUTOLOAD: &'static str = "Cannot resolve Fastify autoload prefix. Use a static directory and literal prefix options.";
    pub(crate) const CONFIGURED_HELPER_PREFIX: &'static str =
        "Configured HTTP helper URL could not be resolved (";

    pub(crate) fn is_configured_helper(&self) -> bool {
        self.message.starts_with(Self::CONFIGURED_HELPER_PREFIX)
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total_routes: usize,
    pub total_files: usize,
    pub dynamic_routes: usize,
}
