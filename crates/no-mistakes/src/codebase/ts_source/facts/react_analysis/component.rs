use no_mistakes_ts_facts::unread::IncompleteFile;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentFacts {
    pub name: String,
    pub file: String,
    pub environment: Environment,
    #[serde(skip)]
    pub(crate) returns_only_null: bool,
    pub has_state: bool,
    pub has_props: bool,
    pub passes_props: bool,
    pub uses_memo: bool,
    pub uses_context_provider: bool,
    pub uses_suspense: bool,
    pub fetches: Vec<FetchCall>,
    pub dependencies: Vec<String>,
    /// Empty in the collected facts, as are `dependencies`, until the request
    /// resolves `rendered` and `import_specifiers`.
    pub children: Vec<ComponentRef>,
    #[serde(skip)]
    pub(crate) rendered: Vec<RenderedChild>,
    /// The specifiers of the file's used runtime imports.
    #[serde(skip)]
    pub(crate) import_specifiers: Arc<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inherited_from_children: Option<AggregatedFacts>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AggregatedFacts {
    pub has_state: bool,
    pub has_props: bool,
    pub passes_props: bool,
    pub uses_memo: bool,
    pub uses_context_provider: bool,
    pub uses_suspense: bool,
    pub has_fetch: bool,
    /// Files below this component that could not be read or parsed. A trait that
    /// is `false` here can still come from one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incomplete_files: Vec<IncompleteFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchCall {
    pub file: String,
    pub exported_name: Option<String>,
    pub shape: Option<String>,
    /// Internal location for aggregate-check suppression. Direct React reports
    /// intentionally retain their established JSON schema.
    #[serde(skip)]
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentRef {
    pub name: String,
    pub file: String,
}

/// A component an element renders, as its file writes it.
#[derive(Debug, Clone)]
pub(crate) struct RenderedChild {
    pub(crate) name: String,
    /// The import it comes from; `None` for a component of the same file.
    pub(crate) specifier: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    Server,
    Client,
    Shared,
    Unknown,
}

impl std::fmt::Display for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Environment::Server => write!(f, "server"),
            Environment::Client => write!(f, "client"),
            Environment::Shared => write!(f, "shared"),
            Environment::Unknown => write!(f, "unknown"),
        }
    }
}

#[derive(Clone)]
pub(crate) struct FileAnalysis {
    pub(crate) components: Arc<Vec<ComponentFacts>>,
}
