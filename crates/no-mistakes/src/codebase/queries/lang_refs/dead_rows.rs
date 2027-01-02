//! Which declarations of a file no other file uses, and which of them unread code
//! could still use.
mod contracts;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod contracts_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod native_receiver_tests;
use super::unread_uses::UnreadUses;
use super::{load, view, PreparedLangContext};
use crate::codebase::queries::diagnostics::{QueryDiagnostics, Reason};
use anyhow::{Context, Result};
use std::path::Path;

pub(crate) struct DeadExportRow {
    pub name: String,
    pub referenced: bool,
    pub importer_count: usize,
    /// No use is known, but one cannot be ruled out.
    pub uncertain: bool,
    pub reason: Option<&'static str>,
}

pub(crate) struct DeadExportRows {
    pub file: String,
    pub generated: bool,
    pub rows: Vec<DeadExportRow>,
    pub diagnostics: QueryDiagnostics,
}

pub(crate) fn language_dead_rows(
    file: &Path,
    names: &[String],
    root: Option<&Path>,
    config: Option<&Path>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file(file, root, config)? else {
        return Ok(None);
    };
    build_dead_rows(&view, names).map(Some)
}

pub(crate) fn language_dead_rows_with_prepared(
    file: &Path,
    names: &[String],
    prepared: PreparedLangContext<'_>,
) -> Result<Option<DeadExportRows>> {
    let Some(view) = load::prepare_file_with_prepared(file, prepared)? else {
        return Ok(None);
    };
    build_dead_rows(&view, names).map(Some)
}

fn build_dead_rows(view: &view::View, names: &[String]) -> Result<DeadExportRows> {
    // Other frontends can omit bindings such as Python module assignments.
    // Imported Rust names may also come from a wildcard re-export.
    let declared: crate::fx::FxHashSet<_> = view.declarations.iter().collect();
    let complete = matches!(&view.facts, view::Facts::Lang(facts, project, _)
        if project(facts).rust_members.get(&view.abs_file).is_some_and(|m| m.exports_complete));
    if complete {
        if let Some(name) = names.iter().find(|name| !declared.contains(*name)) {
            anyhow::bail!("{} exports no `{name}`", view.rel_file);
        }
    }
    let mut wanted = if names.is_empty() {
        view.declarations.clone()
    } else {
        names.to_vec()
    };
    wanted.sort();
    wanted.dedup();
    let mut unread = UnreadUses::new(view);
    let go_facts = match &view.facts {
        view::Facts::Lang(facts, project, _) if view.frontend() == super::kind::Frontend::Go => {
            Some(project(facts))
        }
        _ => None,
    };
    let contracts = go_facts
        .map(|facts| {
            crate::codebase::lang_frontends::go_interfaces::contracts(facts, &view.abs_file)
        })
        .unwrap_or_default();
    let mut extensions = match &view.facts {
        view::Facts::Dotnet(facts) => crate::codebase::dotnet::csharp_invocations::extension_usage(
            facts,
            &view.abs_file,
            &wanted,
        ),
        _ => Default::default(),
    };
    let receivers = super::receivers::Index::build(view);
    let implicit = contracts::collect(view);
    let rows = wanted
        .into_iter()
        .map(|name| {
            let mut users = view.reference_files(&name);
            users.extend(receivers.proven_files(&name));
            let (reason, possible) = if let Some(usage) = extensions.remove(&name) {
                let proven = !usage.files.is_empty();
                users.extend(usage.files);
                (
                    (proven || (users.is_empty() && usage.possible)).then_some("csharp-extension"),
                    usage.possible,
                )
            } else if go_facts.is_some_and(|facts| {
                crate::codebase::lang_frontends::go_test_function(facts, &view.abs_file, &name)
            }) {
                (Some("go-test"), false)
            } else if contracts.retained.contains(name.as_str()) {
                (Some("go-interface"), false)
            } else if contracts.possible.contains(name.as_str()) && users.is_empty() {
                (Some("go-interface"), true)
            } else {
                (None, false)
            };
            let (reason, possible) =
                if users.is_empty() && reason.is_none() && declared.contains(&name) {
                    let hint = native_hint(view, &name, implicit.get(name.as_str()).copied());
                    (hint, hint.is_some())
                } else {
                    (reason, possible)
                };
            let more = unread.add(&view.abs_file, &name, &users);
            DeadExportRow {
                referenced: !users.is_empty(),
                importer_count: users.len(),
                reason,
                uncertain: users.is_empty()
                    && (possible
                        || (reason.is_none()
                            && (more
                                || !declared.contains(&name)
                                || receivers.may_be_used(&name)))),
                name,
            }
        })
        .collect();
    let source = view
        .sources
        .read_source_path(&view.abs_file)
        .with_context(|| format!("reading {}", view.abs_file.display()))?;
    let generated = crate::codebase::generated_sources::is_generated_file(
        &view.root,
        &view.abs_file,
        Some(&source),
        &view.generated_sources,
    );
    let mut diagnostics = unread.diagnostics();
    for file in &contracts.incomplete {
        diagnostics.record_gap(
            file,
            &view.root,
            Reason::ParseError,
            "Could not parse Go declarations for interface analysis".into(),
        );
    }
    Ok(DeadExportRows {
        file: view.rel_file.clone(),
        generated,
        rows,
        diagnostics,
    })
}

// Same-file syntax and implicit dispatch cannot identify an importing file.
fn native_hint(
    view: &view::View,
    name: &str,
    contract: Option<&'static str>,
) -> Option<&'static str> {
    let local = match &view.facts {
        view::Facts::Dotnet(facts) => {
            let visibility = &facts.files.get(&view.abs_file)?.visibility;
            if visibility.overrides.contains(name) {
                return Some("csharp-override");
            }
            visibility.local_uses.contains(name)
        }
        view::Facts::Swift(facts) => {
            let exports = &facts.files.get(&view.abs_file)?.exports;
            if exports.overrides.contains(name) {
                return Some("swift-override");
            }
            exports.local_uses.contains(name)
        }
        _ => false,
    };
    match contract {
        None | Some("unresolved-base") if local => Some("same-file"),
        _ => contract,
    }
}
