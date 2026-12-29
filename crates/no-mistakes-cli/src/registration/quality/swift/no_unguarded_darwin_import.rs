use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    file_diagnostics::{self, InputUncertainty},
    lexical_mask,
    masked_source::FileAllow,
    selected_rule_files_matching_with_sources, source_access,
};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::swift_no_unguarded_darwin_import::evaluate;
pub(crate) use no_mistakes_rules_quality::swift_no_unguarded_darwin_import::RULE_ID;
use rayon::prelude::*;
use rustc_hash::FxHashSet;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub(crate) mod conditions;
pub(crate) mod imports;
pub(crate) mod packages;
use packages::{FileScope, PackageIndex};

const DEFAULT_MODULES: [&str; 1] = ["Darwin"];

#[derive(Deserialize)]
#[serde(default)]
pub(crate) struct Options {
    allow: Vec<String>,
    message: Option<String>,
    modules: Vec<ModuleName>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allow: Vec::new(),
            message: None,
            modules: Vec::from(DEFAULT_MODULES.map(|n| ModuleName(n.to_owned()))),
        }
    }
}

#[derive(Deserialize)]
#[serde(try_from = "String")]
struct ModuleName(String);

impl TryFrom<String> for ModuleName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        if !imports::valid_module_name(&name) {
            return Err("expected a bare Swift module identifier");
        }
        Ok(Self(name))
    }
}

pub(crate) struct CompiledOptions {
    allow: FileAllow,
    message: Option<String>,
    modules: FxHashSet<String>,
}

pub(crate) fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    let package_index = PackageIndex::from_files(
        all_files,
        sources,
        config.tests.swift.toolchain_version.as_deref(),
    );
    for rule in config.rule_applications(RULE_ID) {
        let mut compiled = compile_options(rule.try_rule_options()?)?;
        compiled.allow.setup(root, config, rule, sources);
        let files = selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            all_files,
            sources,
            is_swift_file,
        )?;
        let mut findings: Vec<_> = files
            .par_iter()
            .flat_map_iter(|path| check_file(root, path, &compiled, &package_index, sources))
            .collect();
        findings.extend(compiled.allow.finish(root, sources));
        diagnostics.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(file_diagnostics::sorted(diagnostics))
}

pub(crate) fn compile_options(options: Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        allow: FileAllow::new(&options.allow, &format!("{RULE_ID} options.allow"))?,
        message: options.message.filter(|message| !message.is_empty()),
        modules: options.modules.into_iter().map(|name| name.0).collect(),
    })
}

fn is_swift_file(path: &Path) -> bool {
    path.extension().and_then(|extension| extension.to_str()) == Some("swift")
}

fn check_file(
    root: &Path,
    path: &Path,
    options: &CompiledOptions,
    package_index: &PackageIndex,
    sources: &SourceStore,
) -> Vec<RuleFinding> {
    let scope = package_index.classify(path);
    if matches!(scope, FileScope::Skip) {
        return Vec::new();
    }
    let file = relative_slash_path(root, path);
    let mut findings = match sources.read_source_path(path) {
        Ok(source) => {
            options.allow.checked(path);
            let code = lexical_mask::swift_declaration_mask(&source);
            let uncertainty = match scope {
                FileScope::Uncertain(reason) => Some(reason),
                FileScope::Skip | FileScope::PortableTest => None,
            };
            imports::evaluate_imports(&code, |line, module, guards| {
                evaluate(
                    &file,
                    line,
                    module,
                    guards,
                    &options.modules,
                    uncertainty,
                    options.message.as_deref(),
                )
            })
            .collect()
        }
        Err(error) => vec![source_access::read_failure(root, path, RULE_ID, &error)],
    };
    if options.allow.suppress(&file, !findings.is_empty()) {
        findings.clear();
    }
    findings
}
