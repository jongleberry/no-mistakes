//! A runtime include can name tests that no literal glob matches. Gather the
//! graph facts for those candidates now so discovery and graph building agree.
use super::{runner_primary_filter, PreparedTestProjects, TestRunner};
use crate::codebase::ts_source::{
    facts::{collect_ts_facts_with_context_and_sources, TsFactContext, TsFileFacts},
    relative_slash_path, SourceStore,
};
use no_mistakes_ts_facts::extract::ImportKind;
use std::collections::BTreeMap;

impl PreparedTestProjects {
    #[doc(hidden)]
    pub fn include_runtime_tests(
        &mut self,
        sources: &SourceStore,
        context: &TsFactContext,
    ) -> anyhow::Result<()> {
        let Some(Ok(projects)) = self.projects.get_mut(&TestRunner::Vitest) else {
            return Ok(());
        };
        let mut owners = BTreeMap::new();
        for (index, project) in projects.iter().enumerate() {
            if !project.any_folder.runtime_include {
                continue;
            }
            let scope = crate::config::resolve(
                &self.root,
                std::path::Path::new(project.scope.as_deref().unwrap_or(".")),
            );
            let filter = runner_primary_filter(TestRunner::Vitest, project)?;
            for file in &self.discovery_files {
                if !file.starts_with(&scope)
                    || self.graph_facts.contains_key(file)
                    || oxc_span::SourceType::from_path(file).is_err()
                {
                    continue;
                }
                let rel = relative_slash_path(&self.root, file);
                if !filter.includes(&rel) && !filter.excludes(&rel) {
                    owners
                        .entry(file.clone())
                        .or_insert_with(Vec::new)
                        .push(index);
                }
            }
        }
        if owners.is_empty() {
            return Ok(());
        }
        let plan = self.graph_facts.plan();
        let mut demand = plan;
        demand.function_calls = true;
        demand.imports = true;
        let files = owners.keys().cloned().collect::<Vec<_>>();
        let facts = collect_ts_facts_with_context_and_sources(&files, demand, context, sources);
        for (file, indices) in owners {
            if facts.get(&file).is_some_and(test_api) {
                let pattern = globset::escape(&relative_slash_path(&self.root, &file));
                for index in indices {
                    projects[index].unproven_include.push(pattern.clone());
                }
            }
        }
        self.graph_facts.extend(facts);
        Ok(())
    }
}

fn test_api(file: &TsFileFacts) -> bool {
    file.imported_bindings.iter().any(|binding| {
        binding.specifier == "vitest"
            && !binding.is_type_only
            && matches!(
                binding.imported.as_str(),
                "test" | "it" | "describe" | "suite" | "bench" | "*"
            )
    }) || file.imports.iter().any(|import| {
        matches!(import.kind, ImportKind::Require | ImportKind::Dynamic)
            && import.specifier == "vitest"
    }) || file.function_calls().iter().any(|call| {
        matches!(
            call.callee.split('.').next(),
            Some("test" | "it" | "describe" | "suite")
        )
    })
}
