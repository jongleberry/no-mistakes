use super::queue_origin::imported_origin;
use crate::extract_model::{
    FactoryArgOptions, FactoryBodyDefaults, FactoryCallRef, FileFacts, JobOptionEvidence,
    LocalQueue, PassthroughKind,
};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_factory_defaults<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    if !facts
        .values()
        .any(|file| !file.factory_defaults.calls.is_empty())
    {
        return;
    }
    let mut updates = Vec::new();
    for (path, file) in facts.iter() {
        for call in &file.factory_defaults.calls {
            let body = resolve_body(facts, resolver, remapper, path, file, &call.callee);
            let merged = match body {
                Some(body) => Some(merge_body_and_call(body, call)),
                None if call.unnamed || is_unresolved_import(file, call.declaration) => {
                    let mut open = call.call_evidence.clone();
                    open.open = true;
                    Some(open)
                }
                None => None,
            };
            if let Some(evidence) = merged {
                let body_only =
                    body.is_some_and(|body| !body.evidence.open && body.passthrough.is_none());
                updates.push((path.clone(), call.declaration, evidence, body_only));
            }
        }
    }
    for (path, declaration, evidence, body_only) in updates {
        if let Some(file) = facts.get_mut(&path) {
            file.factory_defaults.resolved.insert(declaration, evidence);
            if body_only {
                file.factory_defaults.body_only.insert(declaration);
            }
        }
    }
}

/// Names are resolved before the defaults, so an import that is left is no known
/// name. It can be an object that holds the name and the options.
fn is_unresolved_import(file: &FileFacts, declaration: u32) -> bool {
    matches!(
        file.queue_declarations.get(&declaration),
        Some(LocalQueue::ImportedName(_))
    )
}

fn resolve_body<'a, R: ImportResolverFacade>(
    facts: &'a HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &'a FileFacts,
    callee: &str,
) -> Option<&'a FactoryBodyDefaults> {
    if let Some(local) = file.factory_defaults.bodies.get(callee) {
        return Some(local);
    }
    let origin = imported_origin(facts, resolver, remapper, path, callee)?;
    let origin_file = facts.get(&origin.file)?;
    let local = origin_file
        .reexports
        .iter()
        .find(|(exported, _)| *exported == origin.export)
        .map(|(_, local)| local.as_str())
        .or_else(|| {
            origin_file
                .exported_initializers
                .get(&origin.export)
                .map(String::as_str)
        })
        .or_else(|| {
            origin_file
                .default_export_alias
                .as_deref()
                .filter(|_| origin.export == "default")
        })
        .unwrap_or(origin.export.as_str());
    origin_file.factory_defaults.bodies.get(local)
}

fn merge_body_and_call(body: &FactoryBodyDefaults, call: &FactoryCallRef) -> JobOptionEvidence {
    let Some(passed) = &body.passthrough else {
        return if body.evidence.open {
            unread_body_and_call(&body.evidence, &call.call_evidence)
        } else {
            body.evidence.clone()
        };
    };
    let given = call
        .arg_options
        .iter()
        .find(|(index, _)| *index == passed.index)
        .map(|(_, options)| options);
    let options = match given {
        _ if call.has_spread_arg => Some(&FactoryArgOptions::Open),
        None | Some(FactoryArgOptions::Absent) => passed.when_absent.as_ref(),
        given => given,
    };
    let defaults = match options {
        Some(FactoryArgOptions::Open) => Some(JobOptionEvidence::open()),
        Some(FactoryArgOptions::Options {
            sets_defaults: true,
            evidence,
        }) => Some(evidence.clone()),
        _ => passed.member_default.clone(),
    };
    match (passed.kind, defaults) {
        (PassthroughKind::OptionsAfterDefaults, defaults) => {
            defaults.unwrap_or_else(|| body.evidence.clone())
        }
        (PassthroughKind::MergeIntoDefaults, defaults) => {
            let mut out = body.evidence.clone();
            if let Some(defaults) = defaults {
                out.absorb(&defaults);
            }
            out.retention.absorb(&passed.after, false);
            out
        }
    }
}

/// The body is not read completely, so what the call sets still counts. The rest
/// stays unknown.
fn unread_body_and_call(body: &JobOptionEvidence, call: &JobOptionEvidence) -> JobOptionEvidence {
    let mut out = call.clone();
    out.absorb(body);
    out.open = true;
    let mut known = body.retention.clone();
    known.forget_unknown();
    out.retention = call.retention.clone();
    out.retention.absorb(&known, false);
    out
}
