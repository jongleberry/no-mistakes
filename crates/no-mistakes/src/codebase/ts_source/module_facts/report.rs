use super::{ModuleDiagnostic, TypeScriptModuleFacts};
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_context_sources_and_session, TsFactContext, TsFactMap, TsFactPlan,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TypeScriptModulesOptions {
    pub files: Vec<PathBuf>,
    #[serde(default)]
    pub root: Option<PathBuf>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleRequest {
    pub files: Vec<PathBuf>,
    pub root: Option<PathBuf>,
    #[serde(default)]
    pub sources: Vec<NamedSource>,
    #[serde(default)]
    pub source_facts: bool,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NamedSource {
    pub file_name: PathBuf,
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeScriptModule {
    pub file_name: PathBuf,
    pub complete: bool,
    #[serde(flatten)]
    pub facts: TypeScriptModuleFacts,
}
#[derive(Debug, Serialize)]
pub struct TypeScriptModulesReport {
    pub modules: Vec<TypeScriptModule>,
}

/// Analyze only explicitly selected modules in one request-local source/fact pass.
pub fn analyze_typescript_modules(
    options: &TypeScriptModulesOptions,
) -> anyhow::Result<TypeScriptModulesReport> {
    analyze_module_request(&ModuleRequest {
        root: options.root.clone(),
        files: options.files.clone(),
        sources: Vec::new(),
        source_facts: false,
    })
}

pub fn analyze_module_request(options: &ModuleRequest) -> anyhow::Result<TypeScriptModulesReport> {
    let root = crate::codebase::ts_resolver::normalize_path(
        &std::env::current_dir()?
            .join(options.root.as_deref().unwrap_or(std::path::Path::new("."))),
    );
    anyhow::ensure!(
        root.is_dir(),
        "TypeScript module root must be an existing directory: {}",
        root.display()
    );
    let normalize = |path: &std::path::Path| {
        crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(&root, path))
    };
    let inputs = options
        .sources
        .iter()
        .map(|source| (normalize(&source.file_name), &source.text))
        .collect::<Vec<_>>();
    let files = options
        .files
        .iter()
        .map(|path| normalize(path))
        .chain(inputs.iter().map(|(path, _)| path.clone()))
        .collect::<Vec<_>>();
    let files = crate::codebase::ts_source::deduplicate_analysis_paths(files.iter());
    let context = TsFactContext {
        root,
        ..TsFactContext::default()
    };
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let sources = session
        .visible_paths(&context.root)
        .source_store_for(&context.root);
    for (path, text) in inputs {
        sources.seed_module(&path, text)?;
    }
    session.prepare_source_config(&context.root, None)?;
    let map = collect_ts_facts_with_context_sources_and_session(
        &session,
        &files,
        TsFactPlan {
            module_bindings: true,
            source_facts: options.source_facts,
            ..TsFactPlan::default()
        },
        &context,
        &sources,
    );
    Ok(project_modules(files, map))
}

// The owner may union module demand with other facts and then consume the map
// here, transferring the uniquely owned payload without copying its vectors.
pub(super) fn project_modules(files: Vec<PathBuf>, map: TsFactMap) -> TypeScriptModulesReport {
    let mut map = map.into_iter().collect::<crate::fx::FxHashMap<_, _>>();
    let modules = files
        .into_iter()
        .map(|file_name| {
            let mut collected = map.remove(&file_name);
            let mut facts = collected
                .as_mut()
                .and_then(|facts| facts.module_bindings.take())
                .map(Arc::unwrap_or_clone)
                .unwrap_or_default();
            if let Some(collected) = &collected {
                if let Some(error) = &collected.operational_error {
                    facts.diagnostics.push(ModuleDiagnostic {
                        kind: "sourceError".into(),
                        message: error.clone(),
                        span: None,
                    });
                } else if let Some(error) = &collected.parse_error {
                    facts.diagnostics.push(ModuleDiagnostic {
                        kind: "parseError".into(),
                        message: error.clone(),
                        span: None,
                    });
                }
            } else {
                facts.diagnostics.push(ModuleDiagnostic {
                    kind: "sourceError".into(),
                    message: "Unsupported source extension or incomplete collection".into(),
                    span: None,
                });
            }
            TypeScriptModule {
                file_name,
                complete: facts.diagnostics.is_empty(),
                facts,
            }
        })
        .collect();
    TypeScriptModulesReport { modules }
}
