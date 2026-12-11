use super::{Export, ExportSearch, ImportedExport, Modules};
use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use dashmap::DashMap;
use rustc_hash::FxBuildHasher;
use std::{path::Path, sync::OnceLock};

type Proof = Result<bool, &'static str>;
type ProofMap<'a> = DashMap<(&'a Path, &'a str), Proof, FxBuildHasher>;
pub(super) type RegistrarProofs<'a> = OnceLock<ProofMap<'a>>;

impl<'a> Modules<'a> {
    pub fn registrar(&self, importer: &Path, import: &'a ImportRef) -> Proof {
        let file = match self.imported_export(importer, &import.specifier, &import.name)? {
            ImportedExport::Runner(Some(export)) => return Ok(matches!(export, Export::Test)),
            ImportedExport::Runner(None) => return Err("the registrar export could not be found"),
            ImportedExport::File(file) => file,
        };
        // Share only completed proofs for the original export. Each cache miss
        // gets its own cycle tracking and full search budget.
        let proofs = self.registrars.get_or_init(ProofMap::default);
        let key = (file, import.name.as_ref());
        if let Some(proof) = proofs.get(&key) {
            return *proof;
        }
        *proofs.entry(key).or_insert_with(|| {
            self.session
                .record_work("playwright.flow_registrar_proofs", 1);
            self.prove_registrar(file, &import.name)
        })
    }

    fn prove_registrar(&self, file: &'a Path, name: &str) -> Proof {
        let mut search = ExportSearch::default();
        let mut next = self.search_file(file, name, &mut search)?;
        while let Some(export) = next {
            match export {
                Export::Test => return Ok(true),
                Export::Expect | Export::OtherRunner => return Ok(false),
                Export::Local(file, facts, name) => {
                    let initializer = facts
                        .fixture_initializers
                        .as_ref()
                        .and_then(|fixtures| fixtures.values.get(name))
                        .ok_or(
                            "the local registrar export has no resolvable fixture initializer",
                        )?;
                    if !initializer.wrappers.is_empty() {
                        return Err(
                            "the registrar fixture initializer uses an unsupported wrapper",
                        );
                    }
                    next = self.import(
                        file,
                        &initializer.import.specifier,
                        &initializer.import.name,
                        &mut search,
                    )?;
                }
            }
        }
        Err("the registrar export could not be found")
    }
}
