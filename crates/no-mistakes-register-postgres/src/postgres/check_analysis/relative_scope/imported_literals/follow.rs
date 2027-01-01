//! An imported name, followed through re-exports to the module declaring it.
use super::CheckFileFacts;
use crate::postgres::embedded::{ExportedLiterals, ImportKind, ImportRequest};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::postgres_analysis::LiteralSupport;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Re-exports followed before giving up.
const DEPTH: u8 = 8;

/// The resolved payload for an imported name.
pub(super) enum Resolved {
    Values(Vec<String>),
    Rows(Vec<BTreeMap<String, String>>),
}

/// The module that declares an imported name, its members, and each re-export
/// passed through on the way, as `(module, name)`.
pub(super) struct Found {
    pub(super) origin: PathBuf,
    pub(super) name: String,
    pub(super) resolved: Resolved,
    pub(super) hops: Vec<(PathBuf, String)>,
}

impl Found {
    pub(super) fn modules(&self) -> impl Iterator<Item = (&PathBuf, &String)> {
        std::iter::once((&self.origin, &self.name))
            .chain(self.hops.iter().map(|(path, name)| (path, name)))
    }
}

/// Join what the fact pass read from each module along the re-export chain.
pub(super) fn follow(
    files: &FileIdMap<CheckFileFacts>,
    support: &mut LiteralSupport<'_>,
    from: &Path,
    request: &ImportRequest,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Option<Found> {
    let mut path = resolve(&request.specifier, from)?;
    let mut name = request.imported.clone();
    let mut hops = Vec::new();
    for _ in 0..DEPTH {
        let evidence = files
            .get(&path)
            .or_else(|| {
                if !support.facts.contains_key(&path) {
                    let facts = (support.load)(&path)?;
                    support.facts.insert(path.clone(), facts);
                }
                support.facts.get(&path)
            })?
            .postgres()
            .importer_evidence
            .as_ref()?;
        match evidence.literals.get(&name, request.kind)? {
            ExportedLiterals::Values(values) => {
                let resolved = Resolved::Values(values.clone());
                return Some(Found {
                    origin: path,
                    name,
                    resolved,
                    hops,
                });
            }
            ExportedLiterals::Lookup(entries) => {
                let mut rows = Vec::new();
                for (key, record) in entries {
                    let ExportedLiterals::Rows(values) =
                        evidence.literals.get(record, ImportKind::Record)?
                    else {
                        return None;
                    };
                    let mut row = values.first()?.clone();
                    row.insert(String::new(), key.clone());
                    rows.push(row);
                    hops.push((path.clone(), record.clone()));
                    hops.extend(
                        evidence
                            .literals
                            .row_lookups(record)
                            .map(|alias| (path.clone(), alias.clone())),
                    );
                }
                return Some(Found {
                    origin: path,
                    name,
                    resolved: Resolved::Rows(rows),
                    hops,
                });
            }
            ExportedLiterals::Rows(rows) => {
                if request.kind == ImportKind::Record {
                    hops.extend(
                        evidence
                            .literals
                            .row_lookups(&name)
                            .map(|alias| (path.clone(), alias.clone())),
                    );
                }
                let resolved = Resolved::Rows(rows.clone());
                return Some(Found {
                    origin: path,
                    name,
                    resolved,
                    hops,
                });
            }
            ExportedLiterals::Follow {
                specifier,
                name: next,
            } => {
                hops.push((path.clone(), name.clone()));
                path = resolve(specifier, &path)?;
                name = next.clone();
            }
        }
    }
    None
}
