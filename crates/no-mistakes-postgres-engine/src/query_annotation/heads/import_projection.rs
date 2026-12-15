//! Resolve only direct source imports against the request's prepared file map.
use super::{HeadProof, Span};
use crate::fx::{FxHashMap, FxHashSet};
use crate::query_annotation::heads::host::{source_failed, FailedSqlSources, HeadHost};
use std::path::{Path, PathBuf};

pub fn project(files: &mut impl HeadHost, resolve: impl Fn(&str, &Path) -> Option<PathBuf>) {
    let observer = no_mistakes_rule_kernel::diagnostics::current();
    let mut effect_resolver = super::effects::Resolver::new(files, &resolve);
    let mut completed: Vec<(PathBuf, Span, HeadProof)> = Vec::new();
    let mut effects: FxHashMap<PathBuf, FxHashSet<Span>> = FxHashMap::default();
    let mut callbacks = Vec::new();
    let mut failed_sources = Vec::<(PathBuf, Span, FailedSqlSources)>::new();
    for (path, file) in files.iter() {
        let Some(heads) = file.heads else {
            continue;
        };
        for pending in &heads.pending_imports {
            let Some(target) = resolve(&pending.specifier, path) else {
                continue;
            };
            if source_failed(files, &target) {
                failed_sources.push((path.clone(), pending.span, [target].into_iter().collect()));
                continue;
            }
            let Some(proof) = files
                .get(&target)
                .and_then(|target| target.heads)
                .and_then(|heads| imported_proof(heads, pending))
            else {
                continue;
            };
            completed.push((path.clone(), pending.span, proof));
        }
        for pending in &heads.pending_returned_params {
            let (proven, failed) = super::returned_params::project(files, &resolve, path, pending);
            if !failed.is_empty() {
                failed_sources.push((path.clone(), pending.span, failed));
            }
            if proven {
                completed.push((path.clone(), pending.span, pending.proof));
            }
        }
        for pending in &heads.pending_namespaces {
            let (proof, failed) = super::namespace_heads::project(files, &resolve, path, pending);
            if !failed.is_empty() {
                failed_sources.push((path.clone(), pending.span, failed));
            }
            if let Some(proof) = proof {
                completed.push((path.clone(), pending.span, proof));
            }
        }
        for pending in &heads.pending_callbacks {
            let Some(target) = resolve(&pending.specifier, path) else {
                continue;
            };
            if source_failed(files, &target) {
                for span in pending.affected_spans() {
                    failed_sources.push((
                        path.clone(),
                        span,
                        [target.clone()].into_iter().collect(),
                    ));
                }
                continue;
            }
            let Some(summary) = files
                .get(&target)
                .and_then(|target| target.heads)
                .and_then(|heads| heads.exported_callbacks.get(&pending.imported))
            else {
                continue;
            };
            if let Some(span) = pending.proven_executor(summary) {
                callbacks.push((path.clone(), span, HeadProof::Literal));
            }
        }
        for pending in &heads.pending_effects {
            let (proven, failed) = effect_resolver.project(path, pending);
            if !failed.is_empty() {
                failed_sources.push((path.clone(), pending.span, failed));
            }
            if proven {
                effects
                    .entry(path.clone())
                    .or_default()
                    .insert(pending.span);
            }
        }
    }
    drop(effect_resolver);
    failed_sources.extend(super::async_returns::project(files, &resolve));
    apply_proofs(files, completed.into_iter().chain(callbacks));
    for (path, approved) in effects {
        let Some(heads) = files.heads_mut(&path) else {
            continue;
        };
        for condition in &heads.conditional_effects {
            if condition.required.iter().all(|span| {
                if let Some(observer) = &observer {
                    observer.increment("postgres.annotation.conditional_effect_approval_checks", 1);
                }
                approved.contains(span)
            }) {
                for &span in &condition.spans {
                    heads.calls.insert(span, HeadProof::Literal);
                }
            }
        }
    }
    for (path, span, failed) in failed_sources {
        files.record(&path, span, failed);
    }
    super::import_gate::retain(files, &resolve);
}

fn imported_proof(
    heads: &super::AnnotationHeads,
    pending: &super::helper_heads::Pending,
) -> Option<HeadProof> {
    match pending.kind {
        super::helper_heads::Kind::Helper => heads.exported_helpers.get(&pending.imported).copied(),
        super::helper_heads::Kind::Value => heads.exported_values.get(&pending.imported).copied(),
        super::helper_heads::Kind::Record => heads
            .exported_records
            .get(&pending.imported)
            .map(|summary| summary.proof()),
        super::helper_heads::Kind::PlainRecord => heads
            .exported_records
            .get(&pending.imported)
            .and_then(|summary| match summary {
                super::helper_records::Summary::Plain(proof) => Some(*proof),
                _ => None,
            }),
        super::helper_heads::Kind::Builder => heads
            .exported_records
            .get(&pending.imported)
            .and_then(|summary| match summary {
                super::helper_records::Summary::Builder { proof, .. } => Some(*proof),
                _ => None,
            }),
    }
}

fn apply_proofs(
    files: &mut impl HeadHost,
    proofs: impl Iterator<Item = (PathBuf, Span, HeadProof)>,
) {
    for (path, span, proof) in proofs {
        if let Some(call) = files
            .heads_mut(&path)
            .and_then(|heads| heads.calls.get_mut(&span))
        {
            *call = proof;
        }
    }
}
