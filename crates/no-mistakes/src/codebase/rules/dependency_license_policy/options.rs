use super::RULE_ID;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::validate_options::{invalid, nonblank, option};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

fn default_report_stale_exceptions() -> bool {
    true
}

#[derive(Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LicenseInputFormat {
    #[default]
    Pnpm,
    NpmQuery,
    YarnTable,
    Cyclonedx,
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Options {
    pub(crate) input_path: String,
    pub(crate) input_format: LicenseInputFormat,
    pub(crate) denied_license_ids: Vec<String>,
    pub(crate) denied_license_prefixes: Vec<String>,
    pub(crate) license_aliases: BTreeMap<String, String>,
    pub(crate) exceptions: Vec<LicenseException>,
    pub(crate) exact_exception_requirements: bool,
    pub(crate) allow_deprecated_license_ids: bool,
    pub(crate) reject_custom_license_references: bool,
    #[serde(default = "default_report_stale_exceptions")]
    pub(crate) report_stale_exceptions: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            input_path: String::new(),
            input_format: LicenseInputFormat::Pnpm,
            denied_license_ids: Vec::new(),
            denied_license_prefixes: Vec::new(),
            license_aliases: BTreeMap::new(),
            exceptions: Vec::new(),
            exact_exception_requirements: false,
            allow_deprecated_license_ids: false,
            reject_custom_license_references: false,
            report_stale_exceptions: default_report_stale_exceptions(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LicenseException {
    pub(crate) license: String,
    #[serde(default)]
    pub(crate) packages: Option<Vec<String>>,
    #[serde(default)]
    pub(crate) reason: String,
}

pub(super) struct CompiledException {
    pub(super) license: String,
    pub(super) license_lower: String,
    pub(super) packages: Option<BTreeSet<String>>,
    pub(super) _reason: String,
}

pub(super) struct CompiledOptions {
    pub(super) input_path: String,
    pub(super) input_format: LicenseInputFormat,
    pub(super) denied_license_ids: BTreeSet<String>,
    pub(super) denied_license_prefixes: Vec<String>,
    pub(super) license_aliases: BTreeMap<String, String>,
    pub(super) exceptions: Vec<CompiledException>,
    pub(super) exact_exception_requirements: bool,
    pub(super) parse_mode: spdx::ParseMode,
    pub(super) reject_custom_license_references: bool,
    pub(super) report_stale_exceptions: bool,
    pub(super) config: ConfigEntries,
}

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    compile(options).map(|_| ())
}

pub(super) fn compile(options: Options) -> Result<CompiledOptions> {
    nonblank(RULE_ID, option("inputPath"), &options.input_path)?;
    let input_path = options.input_path.trim().to_owned();

    let denied_license_ids: BTreeSet<String> = options
        .denied_license_ids
        .into_iter()
        .map(|id| id.trim().to_ascii_lowercase())
        .collect();

    let mut denied_license_prefixes = Vec::with_capacity(options.denied_license_prefixes.len());
    for (index, prefix) in options.denied_license_prefixes.iter().enumerate() {
        nonblank(
            RULE_ID,
            option("deniedLicensePrefixes").index(index),
            prefix,
        )?;
        denied_license_prefixes.push(prefix.trim().to_ascii_lowercase());
    }

    let parse_mode = spdx::ParseMode {
        allow_deprecated: options.allow_deprecated_license_ids,
        allow_postfix_plus_on_gpl: options.allow_deprecated_license_ids,
        ..spdx::ParseMode::STRICT
    };
    let mut license_aliases = BTreeMap::new();
    for (from, to) in options.license_aliases {
        nonblank(RULE_ID, option("licenseAliases").key(&from), &to)?;
        let trimmed_to = to.trim();
        let target_lower = trimmed_to.to_ascii_lowercase();
        if spdx::Expression::parse_mode(trimmed_to, parse_mode).is_err()
            && !denied_license_ids.contains(&target_lower)
        {
            return Err(invalid(
                RULE_ID,
                option("licenseAliases").key(&from),
                format!(
                    "must be a valid SPDX expression or configured denied license ID, got `{trimmed_to}`"
                ),
            ));
        }
        license_aliases.insert(from, trimmed_to.to_owned());
    }

    let mut exceptions = Vec::with_capacity(options.exceptions.len());
    for (index, exc) in options.exceptions.into_iter().enumerate() {
        nonblank(
            RULE_ID,
            option("exceptions").index(index).key("reason"),
            &exc.reason,
        )?;
        let packages = match exc.packages {
            None => None,
            Some(list) => {
                if list.is_empty() {
                    return Err(invalid(
                        RULE_ID,
                        option("exceptions").index(index).key("packages"),
                        "must contain at least one package name or be omitted for a global exception",
                    ));
                }
                let mut set = BTreeSet::new();
                for (pkg_index, pkg) in list.iter().enumerate() {
                    nonblank(
                        RULE_ID,
                        option("exceptions")
                            .index(index)
                            .key("packages")
                            .index(pkg_index),
                        pkg,
                    )?;
                    set.insert(pkg.trim().to_owned());
                }
                Some(set)
            }
        };
        let license = exc.license.trim().to_owned();
        let license_lower = license.to_ascii_lowercase();
        exceptions.push(CompiledException {
            license,
            license_lower,
            packages,
            _reason: exc.reason.trim().to_owned(),
        });
    }

    Ok(CompiledOptions {
        input_path,
        input_format: options.input_format,
        denied_license_ids,
        denied_license_prefixes,
        license_aliases,
        exceptions,
        parse_mode,
        exact_exception_requirements: options.exact_exception_requirements,
        reject_custom_license_references: options.reject_custom_license_references,
        report_stale_exceptions: options.report_stale_exceptions,
        config: ConfigEntries::default(),
    })
}
