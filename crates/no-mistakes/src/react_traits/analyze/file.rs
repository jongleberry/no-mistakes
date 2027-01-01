use crate::codebase::analysis_session::AnalysisSession;
pub use crate::codebase::ts_source::facts::react_analysis::component::FileAnalysis;
use crate::codebase::ts_source::{facts::TsFactContext, SourceStore};
use crate::fetch::imports::runtime_import_specifiers;
use crate::imports::{collect_identifier_references, relative_string};
use crate::react_traits::analyze::components::extract_components;
use crate::react_traits::analyze::environment::{detect_file_environment, FileEnvironment};
use crate::react_traits::analyze::import_table::build_import_table;
use crate::react_traits::analyze::same_file::SameFile;
use crate::react_traits::report::types::{ComponentFacts, Environment, FetchCall};
use crate::react_traits::traits;
use no_mistakes_ts_facts::unread::Unread;
use std::path::Path;
use std::sync::Arc;

#[cfg(not(test))]
macro_rules! allow_empty_component_return {
    () => {
        true
    };
}
#[cfg(test)]
#[macro_use]
mod tests;
mod timing;
use timing::{Timing, When};

pub(crate) fn analyze_file(
    abs_path: &Path,
    root: &Path,
    sources: Option<&SourceStore>,
    session: &AnalysisSession,
) -> Result<FileAnalysis, Unread> {
    let source: Arc<str> =
        SourceStore::read_prepared_or_open(sources, abs_path).map_err(|error| {
            Unread::source(format!("failed to read {}: {error}", abs_path.display()))
        })?;
    session.read_program(abs_path, &source, |program, text| FileAnalysis {
        forwards: FileAnalysis::forwards(program),
        components: analyze_program(abs_path, root, text, program, None),
    })
}

pub(crate) fn collect_components(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    context: &TsFactContext,
    scoping: Option<&oxc_semantic::Scoping>,
) -> Arc<Vec<ComponentFacts>> {
    analyze_program(path, &context.root, source, program, scoping)
}

pub(crate) fn analyze_program(
    abs_path: &Path,
    root: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    scoping: Option<&oxc_semantic::Scoping>,
) -> Arc<Vec<ComponentFacts>> {
    let component_defs = extract_components(program);
    if component_defs.is_empty() && allow_empty_component_return!() {
        return Arc::new(Vec::new());
    }
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("react.detail_passes", 1);
    }
    let rel_path = relative_string(root, abs_path);

    let components = {
        let env = detect_file_environment(program);
        let imports = build_import_table(program);
        let referenced = collect_identifier_references(program);
        let import_specifiers = Arc::new(runtime_import_specifiers(program, &referenced));
        let environment = match env {
            FileEnvironment::Server => Environment::Server,
            FileEnvironment::Client => Environment::Client,
            FileEnvironment::Unknown => Environment::Unknown,
        };
        let same_file = SameFile::collect(program, &imports, &component_defs);
        let exported = component_defs.len();
        let mut defs = component_defs;
        defs.extend(same_file.hidden.iter().cloned());
        let spans: Vec<oxc_span::Span> = defs.iter().map(|def| def.span).collect();
        let dynamic_names = traits::suspense::collect_dynamic_names_for_spans(program, &spans);
        let hits = traits::file_walk::collect_file_trait_hits(
            program,
            &defs,
            &dynamic_names,
            &imports,
            abs_path,
            &same_file,
            scoping,
        );
        let fetches = traits::fetch::collect_fetch_calls_in_file(program, source, &rel_path);

        let timing = if fetches.is_empty() && !source.contains("new") {
            Timing::default()
        } else {
            Timing::collect(program)
        };
        let mut components = Vec::new();
        for (i, def) in defs.into_iter().enumerate() {
            let has_state = hits.has_state[i];
            let has_props = hits.has_props[i];
            let passes_props = hits.passes_props[i];
            let uses_memo = hits.uses_memo[i];
            let uses_context_provider = hits.uses_context_provider[i];
            let uses_suspense = hits.uses_suspense_jsx[i];
            let root_span = same_file.render_root(def.span);
            let missing_instance = timing.missing_instance_call(root_span);
            let mut unknown = missing_instance;
            let component_fetches = fetches
                .iter()
                .filter(|(span, _)| {
                    let when = timing.when(root_span, *span);
                    unknown |= when == When::Unknown;
                    when == When::Render
                        || hits.helpers[i]
                            .iter()
                            .any(|helper| helper.contains_inclusive(*span) && hits.direct(*span))
                })
                .map(|(_, f)| FetchCall {
                    file: f.file.clone(),
                    exported_name: f.cached_function.clone(),
                    shape: Some(format!("{} {}", f.method, f.path)),
                    line: f.line,
                })
                .collect();
            components.push(ComponentFacts {
                name: def.name.clone(),
                file: rel_path.clone(),
                environment: environment.clone(),
                has_state,
                has_props,
                passes_props,
                uses_memo,
                uses_context_provider,
                uses_suspense,
                fetches: component_fetches,
                dependencies: Vec::new(),
                children: Vec::new(),
                rendered: hits.children[i].clone(),
                followed: hits.followed[i].clone(),
                locals: Default::default(),
                import_specifiers: Arc::clone(&import_specifiers),
                returns_only_null: hits.null_only.contains(&def.span),
                inherited_from_children: (unknown || hits.uncertain[i].iter().any(|helper| {
                    fetches.iter().any(|(span, _)| helper.contains_inclusive(*span) && hits.direct(*span))
                })).then(|| crate::react_traits::report::types::AggregatedFacts {
                    incomplete_files: vec![no_mistakes_ts_facts::unread::IncompleteFile {
                        file: rel_path.clone(),
                        reason: "missing-facts".into(),
                        message: if missing_instance {
                            format!("{} calls an instance method that could not be resolved during render. Use a known class and method.", def.name)
                        } else if unknown {
                            format!("{} may invoke a fetch callback during render. Call it explicitly or move it into an event handler.", def.name)
                        } else { format!("{} calls a helper that may fetch. Use a stable binding and explicit arguments.", def.name) },
                    }],
                    ..Default::default()
                }),
            });
        }

        let locals = Arc::new(components.split_off(exported));
        for component in &mut components {
            component.locals = Arc::clone(&locals);
        }
        components
    };

    components.into()
}
