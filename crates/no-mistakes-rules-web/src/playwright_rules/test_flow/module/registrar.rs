use super::{
    AnalysisSession, CheckFactMap, DepGraph, Export, ExportSearch, ImportedExport, Modules,
    PlaywrightFactPlan,
};
use dashmap::DashMap;
use no_mistakes_playwright::schema::ImportRef;
use rustc_hash::FxBuildHasher;
use std::{path::Path, sync::OnceLock};

type Proof = Result<bool, &'static str>;
type ProofMap<'a> = DashMap<(&'a Path, std::sync::Arc<str>), Proof, FxBuildHasher>;
pub(super) type RegistrarProofs<'a> = OnceLock<ProofMap<'a>>;

impl<'a> Modules<'a> {
    pub fn new(
        facts: &'a CheckFactMap,
        graph: &'a DepGraph,
        session: &'a AnalysisSession,
        plan: &'a PlaywrightFactPlan,
    ) -> Self {
        Self {
            facts,
            plan,
            graph,
            session,
            dynamic: Default::default(),
            registrars: Default::default(),
        }
    }

    pub(super) fn configured(&self, importer: &Path, specifier: &str) -> bool {
        self.plan
            .flow_packages
            .get(importer)
            .is_some_and(|packages| packages.contains(specifier))
    }

    pub fn registrar(&self, importer: &Path, import: &ImportRef) -> Proof {
        if import.name.as_ref() == "test" && self.configured(importer, &import.specifier) {
            return Ok(true);
        }
        let file = match self.imported_export(importer, &import.specifier, &import.name)? {
            ImportedExport::Runner(Some(export)) => return Ok(matches!(export, Export::Test)),
            ImportedExport::Runner(None) => return Err("the registrar export could not be found"),
            ImportedExport::File(file) => file,
        };
        // Share only completed proofs for the original export. Each cache miss
        // gets its own cycle tracking and full search budget.
        let proofs = self.registrars.get_or_init(ProofMap::default);
        let key = (file, std::sync::Arc::clone(&import.name));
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
                    if !initializer.preserves_flow_registrar() {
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
