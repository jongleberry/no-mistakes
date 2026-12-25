use super::queue_origin::imported_origin;
use crate::extract_model::{
    FactoryArgOptions, FactoryBodyDefaults, FactoryCallRef, FileFacts, JobOptionEvidence,
    PassthroughKind,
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
                None if call.unnamed => {
                    let mut open = call.call_evidence.clone();
                    open.open = true;
                    Some(open)
                }
                None => None,
            };
            if let Some(evidence) = merged {
                updates.push((path.clone(), call.declaration, evidence));
            }
        }
    }
    for (path, declaration, evidence) in updates {
        if let Some(file) = facts.get_mut(&path) {
            file.factory_defaults.resolved.insert(declaration, evidence);
        }
    }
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
    if call.has_spread_arg {
        let mut open = body.evidence.clone();
        open.open = true;
        return open;
    }
    let Some((param_index, kind)) = body.passthrough else {
        return body.evidence.clone();
    };
    let arg = call
        .arg_options
        .iter()
        .find(|(index, _)| *index == param_index)
        .map(|(_, options)| options);
    match kind {
        PassthroughKind::OptionsAfterDefaults => match arg {
            None | Some(FactoryArgOptions::Absent | FactoryArgOptions::NonOptions) => {
                body.evidence.clone()
            }
            Some(FactoryArgOptions::Open) => JobOptionEvidence::open(),
            Some(FactoryArgOptions::Options {
                sets_defaults: false,
                ..
            }) => body.evidence.clone(),
            Some(FactoryArgOptions::Options {
                sets_defaults: true,
                evidence,
            }) => {
                if evidence.open && !body.evidence.keys.is_empty() {
                    JobOptionEvidence::open()
                } else {
                    evidence.clone()
                }
            }
        },
        PassthroughKind::MergeIntoDefaults => {
            let mut out = body.evidence.clone();
            match arg {
                Some(FactoryArgOptions::Open) => out.open = true,
                Some(FactoryArgOptions::Options {
                    sets_defaults: true,
                    evidence,
                }) => out.absorb(evidence),
                _ => {}
            }
            out
        }
    }
}
