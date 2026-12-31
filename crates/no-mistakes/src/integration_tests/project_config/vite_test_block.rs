use crate::integration_tests::test_config::shared::top_level_object_bindings;
use anyhow::Result;
use std::path::Path;

mod evidence;
mod object;
use evidence::{exported_config_evidence, TestBlockEvidence};

/// Whether a Vite config writes the nested object Vitest reads. A bare Vite
/// config does not prove that the project uses Vitest.
#[doc(hidden)]
pub fn vite_config_has_test_block(path: &Path, source: &str) -> Result<bool> {
    crate::integration_tests::runner_config::with_program(path, source, |program, _| {
        let bindings = top_level_object_bindings(program);
        let evidence = program
            .body
            .iter()
            .find_map(|statement| exported_config_evidence(statement, &bindings))
            .unwrap_or(TestBlockEvidence::Absent);
        match evidence {
            TestBlockEvidence::Present => Ok(true),
            TestBlockEvidence::Absent => Ok(false),
            TestBlockEvidence::Inconclusive => anyhow::bail!(
                "cannot decide whether {} exports a Vitest test block",
                path.display()
            ),
        }
    })?
}
