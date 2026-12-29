use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use crate::codebase::lang_frontends::configured_roots;
use crate::codebase::lang_frontends::source_text::{read_or_record, SourceLanguage};
use crate::codebase::test_discovery::DiscoveredTests;
use crate::codebase::ts_source::relative_slash_path;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::{TestFramework, Warning};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod settings;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

const SERVICE: &str = "META-INF/services/org.junit.jupiter.api.extension.Extension";

#[derive(Default)]
struct Registration<'a> {
    descriptors: Vec<&'a Path>,
    settings: Vec<&'a Path>,
}

pub(super) fn warn(
    prepared: &PreparedTestPlanRequest,
    framework: TestFramework,
    changed: &[PathBuf],
    tests: &DiscoveredTests,
    warnings: &mut Vec<Warning>,
) -> anyhow::Result<()> {
    if framework != TestFramework::Java {
        return Ok(());
    }
    let production: BTreeSet<_> = changed
        .iter()
        .map(PathBuf::as_path)
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "java")
                && !tests.targets_by_path.contains_key(*path)
        })
        .collect();
    if production.is_empty() {
        return Ok(());
    }
    let sources = prepared.source_store();
    for registration in registrations(prepared) {
        if registration.descriptors.is_empty()
            || !settings::enabled(sources, &registration.settings)
        {
            continue;
        }
        let graph = prepared.graph()?;
        for descriptor in registration.descriptors {
            let Some(text) = read_or_record(descriptor, SourceLanguage::Java, sources) else {
                continue;
            };
            let name = relative_slash_path(&prepared.root, descriptor);
            for file in affected_files(graph, &production, &text) {
                warnings.push(Warning {
                    r#type: "junit-extension-autodetection".into(),
                    file: relative_slash_path(&prepared.root, file),
                    line: None,
                    message: format!("Tests using a JUnit extension registered in `{name}` may be missing. Run the suites that load this descriptor with extension autodetection enabled."),
                });
            }
        }
    }
    Ok(())
}

fn registrations(prepared: &PreparedTestPlanRequest) -> impl Iterator<Item = Registration<'_>> {
    let roots = configured_roots(&prepared.root, &prepared.config.tests.java.packages);
    let mut registrations = BTreeMap::<_, Registration>::new();
    for path in prepared.root_visible_paths() {
        let descriptor = path.ends_with(SERVICE);
        if !descriptor && !settings::candidate(path) {
            continue;
        }
        // Nested configured packages own their settings independently.
        if let Some((index, _)) = roots
            .iter()
            .enumerate()
            .filter(|(_, r)| path.starts_with(r))
            .max_by_key(|(_, r)| r.components().count())
        {
            let registration = registrations.entry(index).or_default();
            if descriptor {
                registration.descriptors.push(path);
            } else {
                registration.settings.push(path);
            }
        }
    }
    registrations.into_values()
}

fn affected_files<'a>(
    graph: &DepGraph,
    production: &BTreeSet<&'a Path>,
    text: &str,
) -> BTreeSet<&'a Path> {
    let mut affected = BTreeSet::new();
    // ServiceLoader defines one binary name per line with a trailing # comment.
    // Java properties parsers instead interpret escapes and continuations.
    for provider in text
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|s| !s.is_empty())
    {
        // ServiceLoader uses binary names, but the module index holds the outer class.
        let outer = provider.split_once('$').map_or(provider, |(name, _)| name);
        for path in graph.java_module_files(outer) {
            affected.extend(production.get(path).copied());
            for (target, kind) in graph
                .dependencies_of_node(&NodeId::file(path))
                .into_iter()
                .flatten()
            {
                if *kind == EdgeKind::JavaImport {
                    affected.extend(target.as_file().and_then(|p| production.get(p).copied()));
                }
            }
        }
    }
    affected
}
