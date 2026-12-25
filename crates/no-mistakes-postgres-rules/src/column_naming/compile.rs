use super::compile_fk::{compile_foreign_keys, ForeignCompiled};
use super::compiled::{Compiled, ForbiddenCheck, NameTypeCheck, NameTypeMode, TypeCheck};
use super::Options;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowEntry, AllowList};
use regex::Regex;
use std::collections::BTreeSet;

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(super::RULE_ID, &options.schema_catalog_path)?;
    let foreign = compile_foreign_keys(&options.foreign_keys)?;
    assemble(options, foreign, message)
}

fn assemble(
    options: &Options,
    foreign: ForeignCompiled,
    message: Option<String>,
) -> Result<Compiled> {
    Ok(Compiled {
        type_rules: compile_type_rules(&options.type_rules)?,
        name_type_rules: compile_name_types(&options.name_type_rules)?,
        skip_generated: options.skip_generated_columns,
        ignore: compile_ignores(&options.ignore_table_patterns)?,
        forbidden: compile_forbidden(&options.forbidden_column_names)?,
        suffixes: foreign.suffixes,
        reserved: foreign.reserved,
        target_mode: foreign.target_mode,
        target_names: foreign.target_names,
        check_self: foreign.check_self,
        allow_referenced_column_name: foreign.allow_referenced_column_name,
        singular: foreign.singular,
        follow: foreign.follow,
        require: foreign.require,
        allow: AllowList::compile(
            super::RULE_ID,
            options
                .allow
                .iter()
                .map(|entry| AllowEntry {
                    object: entry.object.clone(),
                    reason: entry.reason.clone(),
                })
                .collect(),
        )?,
        message,
        config: Default::default(),
    })
}

fn compile_type_rules(rules: &[super::TypeRule]) -> Result<Vec<TypeCheck>> {
    rules
        .iter()
        .map(|rule| {
            if rule.types.is_empty() {
                bail!("postgres-column-naming option typeRules: empty types");
            }
            let pattern = regex("typeRules", &rule.name_pattern)?;
            Ok(TypeCheck {
                canonical_types: rule
                    .types
                    .iter()
                    .map(|ty| canonical_base_type(ty))
                    .collect(),
                pattern,
                raw: rule.name_pattern.clone(),
                hint: optional_hint("typeRules", rule.hint.clone())?,
            })
        })
        .collect()
}

fn compile_name_types(rules: &[super::NameTypeRule]) -> Result<Vec<NameTypeCheck>> {
    rules
        .iter()
        .map(|rule| {
            if rule.name_pattern.trim().is_empty() {
                bail!("postgres-column-naming option nameTypeRules: namePattern is required");
            }
            let mode = match (&rule.types, &rule.forbidden_types) {
                (Some(_), Some(_)) => {
                    bail!(
                        "postgres-column-naming option nameTypeRules: set either types or forbiddenTypes, not both"
                    );
                }
                (Some(types), None) => {
                    if types.is_empty() {
                        bail!("postgres-column-naming option nameTypeRules: empty types");
                    }
                    let canonical = types.iter().map(|ty| canonical_base_type(ty)).collect();
                    NameTypeMode::Allowed {
                        display: types.clone(),
                        canonical,
                    }
                }
                (None, Some(forbidden)) => {
                    if forbidden.is_empty() {
                        bail!("postgres-column-naming option nameTypeRules: empty forbiddenTypes");
                    }
                    if forbidden.iter().any(|ty| ty.trim().is_empty()) {
                        bail!(
                            "postgres-column-naming option nameTypeRules: empty forbiddenTypes entry"
                        );
                    }
                    NameTypeMode::Forbidden(
                        forbidden.iter().map(|ty| canonical_base_type(ty)).collect(),
                    )
                }
                (None, None) => {
                    bail!("postgres-column-naming option nameTypeRules: empty types");
                }
            };
            let hint = optional_hint("nameTypeRules", rule.hint.clone())?;
            Ok(NameTypeCheck {
                pattern: regex("nameTypeRules", &rule.name_pattern)?,
                raw: rule.name_pattern.clone(),
                mode,
                hint,
            })
        })
        .collect()
}

fn compile_forbidden(rules: &[super::ForbiddenName]) -> Result<Vec<ForbiddenCheck>> {
    let mut seen = BTreeSet::new();
    let mut compiled = Vec::new();
    for rule in rules {
        if rule.pattern.trim().is_empty() {
            bail!("postgres-column-naming option forbiddenColumnNames: empty pattern");
        }
        if rule.hint.trim().is_empty() {
            bail!("postgres-column-naming option forbiddenColumnNames: empty hint");
        }
        if !seen.insert(rule.pattern.clone()) {
            bail!(
                "postgres-column-naming option forbiddenColumnNames: duplicate pattern {}",
                rule.pattern
            );
        }
        compiled.push(ForbiddenCheck {
            pattern: regex("forbiddenColumnNames", &rule.pattern)?,
            raw: rule.pattern.clone(),
            hint: rule.hint.clone(),
        });
    }
    Ok(compiled)
}

fn compile_ignores(patterns: &[String]) -> Result<Vec<Regex>> {
    patterns
        .iter()
        .map(|pattern| regex("ignoreTablePatterns", pattern))
        .collect()
}

pub(super) fn regex(option: &str, pattern: &str) -> Result<Regex> {
    if pattern.trim().is_empty() {
        bail!("postgres-column-naming option {option}: empty pattern");
    }
    Regex::new(pattern).map_err(|error| {
        anyhow::anyhow!("postgres-column-naming option {option}: invalid regex: {error}")
    })
}

pub(super) use super::types::{canonical_base_type, lists_type};

pub(super) fn optional_hint(option: &str, hint: Option<String>) -> Result<Option<String>> {
    match hint.as_deref() {
        None => Ok(None),
        Some(value) if value.trim().is_empty() => {
            bail!("postgres-column-naming option {option}: empty hint")
        }
        Some(value) => Ok(Some(value.to_string())),
    }
}
