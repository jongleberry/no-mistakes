use super::{PolicyRules, CORE_FALLBACK};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfigCatalog};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use crate::fx::PathSet;
use std::path::Path;

#[test]
fn core_fallback_policy_hooks_are_safe_noops() {
    let table: &PolicyRules = &CORE_FALLBACK;
    let root = Path::new(".");
    let rule = RuleDef::default();
    let config = NoMistakesConfig::default();
    let sources = source_store_for_files(&[]);

    let payload =
        (table.declared_payload_diagnostics)(root, &config, &[], &sources, false).unwrap();
    assert!(payload.findings.is_empty() && payload.advisories.is_empty());

    (table.dependency_license_validate)(&rule).unwrap();
    let license =
        (table.dependency_license_diagnostics)(root, &config, &[], &sources, false).unwrap();
    assert!(license.findings.is_empty() && license.advisories.is_empty());

    let catalog = TsConfigCatalog::from_visible_and_sources(root, &[], &[], &sources);
    let session = AnalysisSession::disabled();
    let visible = PathSet::default();
    let resolver = ScopedImportResolver::new_in_session(&catalog, &visible, &session);
    assert!(
        (table.production_dep_check)(root, &config, &[], &sources, None, &resolver)
            .unwrap()
            .is_empty()
    );
}
