use super::{CheckFileFacts, FileIdMap};
use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub(super) fn needed(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.into_iter().any(|(_, file)| {
        !file.postgres().sql_identifier_syntax.named_calls.is_empty()
            || file
                .postgres()
                .embedded_sql
                .iter()
                .any(|(_, sql)| !sql.pending_relative.typed.named_calls.is_empty())
    })
}

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf> + Sync,
) {
    for (path, index, seq, ambiguous) in selections(files, resolve).into_iter().flatten() {
        let file = files
            .get_mut(&path)
            .unwrap()
            .postgres_mut()
            .embedded_mut(index);
        let pending = &mut file.pending_relative;
        let (_, call) = pending.typed.named_calls.get_mut(&seq).unwrap();
        if ambiguous {
            // Use the same gap policy as an executor with unresolved SQL.
            *call = EmbeddedSqlCall {
                line: call.line,
                callee: std::mem::take(&mut call.callee),
                kind: EmbeddedSqlKind::Dynamic,
                unproven_receiver_evidence: Some(
                    no_mistakes_postgres_engine::embedded::EmbeddedSqlReceiverEvidence {
                        ambiguous_export: true,
                        ..Default::default()
                    },
                ),
                ..Default::default()
            };
        }
        pending.typed.proven.insert(seq);
    }
}

type Selection = (PathBuf, usize, u32, bool);

// Keep trace cells and borrowed callers local to the read phase. Apply the
// selected calls only after every worker has finished reading export facts.
fn selections(
    files: &FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf> + Sync,
) -> Vec<Vec<Selection>> {
    let traces =
        dashmap::DashMap::<_, Arc<OnceLock<Evidence>>, _>::with_hasher(rustc_hash::FxBuildHasher);
    let mut callers: Vec<_> = files.iter().collect();
    super::batches::map(&mut callers, |batch| {
        let mut selected = Vec::new();
        for &(path, file) in &*batch {
            let mut origins = FxHashMap::default();
            for (index, (profile, sql)) in file.postgres().embedded_sql.iter().enumerate() {
                let module = profile.import_specifier.as_str();
                for (&seq, (_, call)) in &sql.pending_relative.typed.named_calls {
                    let evidence = origins
                        .entry((module, call.callee.as_str()))
                        .or_insert_with(|| {
                            let (source, name) = imported(file, &call.callee)?;
                            let target = resolve(source, path)?;
                            // Release the shard before traversing re-exports. Each walk
                            // owns its cycle guard and publishes only its result.
                            let key = (module, target.clone(), name);
                            let cell = Arc::clone(traces.entry(key).or_default().value());
                            Some(
                                cell.get_or_init(|| {
                                    trace(files, module, &resolve, target, name, None)
                                })
                                .clone(),
                            )
                        });
                    let Some(evidence) = evidence else { continue };
                    if let Some(ambiguous) = evidence.ambiguity(profile) {
                        selected.push((path.to_owned(), index, seq, ambiguous));
                    }
                }
            }
        }
        selected
    })
}

fn imported<'a>(file: &'a CheckFileFacts, local: &str) -> Option<(&'a str, &'a str)> {
    file.ts
        .imported_bindings
        .iter()
        .find(|i| !i.is_type_only && i.kind == ImportedBindingKind::Named && i.local == local)
        .map(|i| (i.specifier.as_str(), i.imported.as_str()))
}

// The module determines where traversal stops. Profiles targeting it may
// select different subsets of the names reached there.
#[derive(Clone, Default)]
struct Evidence {
    names: Vec<String>,
    other: bool,
}

impl Evidence {
    /// None means no selected provider. An additional unselected or unknown
    /// provider keeps the call ambiguous even when one provider is selected.
    fn ambiguity(&self, profile: &EmbeddedSqlOptions) -> Option<bool> {
        let mut selected = false;
        let mut other = self.other;
        for name in &self.names {
            if profile.selects_executor_name(name) {
                selected = true;
            } else {
                other = true;
            }
        }
        selected.then_some(other)
    }
}

// Explicit value exports shadow stars. Visit each module/name once so cycles
// and diamonds do not introduce additional providers.
fn trace(
    files: &FileIdMap<CheckFileFacts>,
    module: &str,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
    target: PathBuf,
    name: &str,
    mut support: Option<&mut no_mistakes_core::codebase::postgres_analysis::LiteralSupport<'_>>,
) -> Evidence {
    let mut result = Evidence::default();
    let mut seen = FxHashSet::default();
    let mut work = vec![(target, name.to_owned())];
    while let Some((path, name)) = work.pop() {
        if !seen.insert((path.clone(), name.clone())) {
            continue;
        }
        let file = files.get(&path).filter(|file| file.parsed).or_else(|| {
            // A low-only scan stores out-of-scope sources without parsing.
            // Ask the session for export facts only along the selected path.
            let support = support.as_deref_mut()?;
            if !support.facts.contains_key(&path) {
                let facts = (support.load)(&path)?;
                support.facts.insert(path.clone(), facts);
            }
            support.facts.get(&path)
        });
        let Some(file) = file else {
            result.other = true;
            continue;
        };
        let mut follow = |source: &str, original: &str| {
            if source == module {
                result.names.push(original.to_owned());
            } else if let Some(next) = resolve(source, &path) {
                work.push((next, original.to_owned()));
            } else {
                result.other = true;
            }
        };
        if let Some(binding) = file
            .ts
            .exported_bindings
            .iter()
            .find(|b| b.exported == name)
        {
            if let Some(source) = &binding.specifier {
                follow(source, &binding.local);
            } else if let Some((source, original)) = imported(file, &binding.local) {
                follow(source, original);
            } else {
                result.other = true;
            }
        } else if name != "default" {
            for source in &file.ts.star_reexport_specifiers {
                follow(source, &name);
            }
        }
    }
    result
}

pub(super) mod low;
