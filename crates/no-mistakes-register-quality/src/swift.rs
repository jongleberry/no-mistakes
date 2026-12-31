pub mod max_lines_per_file;
pub mod no_raw_print;
pub mod no_unguarded_darwin_import;
pub mod viewmodel_main_actor;

use anyhow::Result;
use no_mistakes_core::codebase::rules::lexical_mask::swift_code_mask;
use no_mistakes_core::codebase::rules::masked_source::{
    run_masked_diagnostics, scan_masked_file_checked, scan_masked_files_checked, FileAllow,
    MaskedFileContext, MaskedRuleRequest,
};
use no_mistakes_core::codebase::rules::rule_set::SwiftQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::de::DeserializeOwned;
use std::path::Path;

pub(crate) static RULES: SwiftQualityRules = SwiftQualityRules {
    validate_max_lines_per_file,
    validate_no_raw_print,
    validate_no_unguarded_darwin_import,
    validate_viewmodel_main_actor,
    max_lines_check: max_lines_per_file::check,
    max_lines_diagnostics: max_lines_per_file::diagnostics_with_files_and_sources,
    no_raw_print_diagnostics_prepared: no_raw_print::diagnostics_prepared,
    no_unguarded_darwin_import_diagnostics:
        no_unguarded_darwin_import::diagnostics_with_files_and_sources,
    viewmodel_main_actor_diagnostics_prepared: viewmodel_main_actor::diagnostics_prepared,
};

pub(super) fn is_swift_file(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("swift")
}

pub(super) fn run_swift_masked_diagnostics<Opt, Compiled>(
    request: MaskedRuleRequest<'_>,
    compile: fn(Opt) -> Result<Compiled>,
    allow_of: fn(&Compiled) -> &FileAllow,
    allow_mut_of: fn(&mut Compiled) -> &mut FileAllow,
    mask: fn(&str) -> String,
    detect: fn(&Compiled, &str, &str, &str) -> Vec<RuleFinding>,
) -> Result<AnalysisDiagnostics>
where
    Opt: DeserializeOwned + Default,
{
    let rule_id = request.rule_id;
    run_masked_diagnostics(
        request,
        is_swift_file,
        |r, c, rule, s| {
            let mut opts = compile(rule.try_rule_options()?)?;
            allow_mut_of(&mut opts).setup(r, c, rule, s);
            Ok(opts)
        },
        allow_of,
        |root, opts, files, sources, session, defer_suppression| {
            scan_masked_files_checked(
                root,
                opts,
                files,
                sources,
                session,
                defer_suppression,
                |r, path, o, s, sess, defer| {
                    scan_masked_file_checked(
                        MaskedFileContext::new(r, path, rule_id, allow_of(o), s, defer),
                        sess,
                        mask,
                        |source, code, rel| detect(o, source, code, rel),
                    )
                },
            )
        },
    )
}

// Masking only replaces bytes with spaces, so it cannot introduce a required
// keyword. An empty scan still records allow entries and applies suppression.
fn mask_candidate(source: &str, required: &str) -> String {
    if source.contains(required) {
        swift_code_mask(source)
    } else {
        String::new()
    }
}

macro_rules! swift_masked_diagnostics {
    ($rule_id:expr, $compile:ident, $required:literal, $detect:path) => {
        pub fn diagnostics_prepared(
            root: &std::path::Path,
            config: &no_mistakes_core::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &no_mistakes_core::codebase::ts_source::SourceStore,
            session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
            defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            super::run_swift_masked_diagnostics(
                no_mistakes_core::codebase::rules::masked_source::MaskedRuleRequest {
                    root,
                    config,
                    rule_id: $rule_id,
                    all_files,
                    sources,
                    session,
                    defer_suppression,
                },
                $compile,
                |opts| &opts.allow,
                |opts| &mut opts.allow,
                |source| super::mask_candidate(source, $required),
                $detect,
            )
        }
    };
}
use swift_masked_diagnostics;

fn validate_max_lines_per_file(rule: &RuleDef, root: &Path) -> Result<()> {
    max_lines_per_file::prepared::PreparedRule::new(&rule.strict_rule_options()?, root, &[])
        .map(drop)
}

fn validate_no_raw_print(rule: &RuleDef) -> Result<()> {
    no_raw_print::compile_options(rule.strict_rule_options()?).map(drop)
}

fn validate_no_unguarded_darwin_import(rule: &RuleDef) -> Result<()> {
    no_unguarded_darwin_import::compile_options(rule.strict_rule_options()?).map(drop)
}

fn validate_viewmodel_main_actor(rule: &RuleDef) -> Result<()> {
    viewmodel_main_actor::compile_options(rule.strict_rule_options()?).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_mask_skips_only_files_missing_the_required_literal() {
        let call = include_str!(
            "../../../test-cases/rules/swift-no-raw-print/fixture/fail/Qualified.swift"
        );
        let model = include_str!(
            "../../../test-cases/rules/swift-viewmodel-main-actor/fixture/fail/BareViewModel.swift"
        );
        assert!(mask_candidate(call, "class").is_empty());
        assert!(mask_candidate(model, "print").is_empty());
        assert_eq!(mask_candidate(call, "print"), swift_code_mask(call));
        assert_eq!(mask_candidate(model, "class"), swift_code_mask(model));
    }
}
