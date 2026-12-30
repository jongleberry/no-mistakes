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
    #[doc(hidden)]
    pub returns_only_null: bool,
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
    #[doc(hidden)]
    pub rendered: Vec<RenderedChild>,
    /// Children that only the trait report follows; not in `rendered`.
    #[serde(skip)]
    pub(crate) followed: Vec<RenderedChild>,
    /// The file's components that it does not export, shared by its components.
    #[serde(skip)]
    pub(crate) locals: Arc<Vec<ComponentFacts>>,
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

/// The component `name` among `components`, all of one file: an exported one,
/// or else one that the file does not export.
pub(crate) fn find_component<'a>(
    components: &'a [ComponentFacts],
    name: &str,
) -> Option<&'a ComponentFacts> {
    let hidden = components.first().into_iter().flat_map(|c| c.locals.iter());
    components.iter().chain(hidden).find(|c| c.name == name)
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

#[cfg(feature = "test-support")]
impl ComponentFacts {
    #[doc(hidden)]
    pub fn test_client(name: &str, file: &str, children: Vec<ComponentRef>) -> Self {
        Self {
            name: name.to_string(),
            file: file.to_string(),
            environment: Environment::Client,
            has_state: false,
            has_props: false,
            passes_props: false,
            uses_memo: false,
            uses_context_provider: false,
            uses_suspense: false,
            fetches: Vec::new(),
            dependencies: Vec::new(),
            children,
            returns_only_null: false,
            rendered: Vec::new(),
            followed: Default::default(),
            locals: Default::default(),
            import_specifiers: Default::default(),
            inherited_from_children: None,
        }
    }
}

/// A component an element renders, as its file writes it.
#[derive(Debug, Clone)]
#[doc(hidden)]
pub struct RenderedChild {
    pub name: String,
    /// The import it comes from; `None` for a component of the same file.
    pub specifier: Option<String>,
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

#[doc(hidden)]
pub struct FileAnalysis {
    pub components: Arc<Vec<ComponentFacts>>,
    pub forwards: Vec<(String, RenderedChild)>,
}

impl FileAnalysis {
    pub(crate) fn forwards(program: &oxc_ast::ast::Program<'_>) -> Vec<(String, RenderedChild)> {
        let mut forwards = Vec::new();
        for stmt in &program.body {
            let oxc_ast::ast::Statement::ExportFromDeclaration(export) = stmt else {
                continue;
            };
            if export.export_kind.is_type() {
                continue;
            }
            for spec in &export.specifiers {
                if !spec.export_kind.is_type() {
                    forwards.push((
                        crate::ast::module_export_name(&spec.exported).into_owned(),
                        RenderedChild {
                            name: crate::ast::module_export_name(&spec.local).into_owned(),
                            specifier: Some(crate::ast::js_literal(&export.source).into_owned()),
                        },
                    ));
                }
            }
        }
        forwards
    }
}
