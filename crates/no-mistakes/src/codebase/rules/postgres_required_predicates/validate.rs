use super::{AllowEntry, CompiledRelation, Options, PartitionExemption, RelationOption, RequiredColumn, RULE_ID};
use crate::codebase::postgres::idents::{parse_relation_identity, relation_suffix_key, relation_suffix_name};
use anyhow::{bail, Context, Result};
use std::collections::BTreeSet;

pub(super) fn check(opts: &Options) -> Result<()> {
    crate::codebase::postgres::compile_sql_include(&opts.sql_include)
        .with_context(|| format!("{RULE_ID}: options.sqlInclude"))?;
    match opts.partition_keys.as_str() {
        "" | "off" => {}
        "require" => {
            if opts.schema_catalog_path.trim().is_empty() {
                return Err(no_mistakes_postgres_engine::catalog::MissingCatalogPath::new(
                    format!("{RULE_ID} option schemaCatalogPath: required when partitionKeys is require"),
                ).into());
            }
        }
        _ => bail!("{RULE_ID} option partitionKeys: expected require or off"),
    }
    distinct_tables(&opts.partition_key_exemptions)?;
    distinct_allows(&opts.allow)?;
    crate::codebase::postgres::AllowList::compile(RULE_ID, opts.allow.clone())?;
    Ok(())
}

pub(super) fn compile_relations(relations: &[RelationOption]) -> Result<Vec<CompiledRelation>> {
    relations
        .iter()
        .map(|relation| {
            Ok(CompiledRelation {
                table: relation.table.clone(),
                require: relation.require.clone(),
                require_columns: relation
                    .require_columns
                    .iter()
                    .map(|configured| {
                        let trimmed = configured.trim();
                        if trimmed.is_empty() {
                            bail!("{RULE_ID} option requireColumns: empty column name");
                        }
                        let key = parse_relation_identity(configured)
                            .filter(|key| relation_suffix_key(key) == key)
                            .with_context(|| format!("{RULE_ID} option requireColumns: expected a column identifier, got {configured:?}"))?;
                        if !key.starts_with('"')
                            && trimmed.chars().any(|character| character.is_ascii_uppercase())
                        {
                            bail!(
                                "{RULE_ID} option requireColumns: unquoted identifier {configured:?} contains uppercase letters; write '\"{trimmed}\"' to match the quoted name or '{}' to match lowercase",
                                trimmed.to_ascii_lowercase()
                            );
                        }
                        Ok(RequiredColumn { configured: configured.clone(), name: relation_suffix_name(&key) })
                    })
                    .collect::<Result<Vec<_>>>()?,
            })
        })
        .collect()
}

fn distinct_tables(entries: &[PartitionExemption]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for entry in entries {
        if entry.table.trim().is_empty() {
            bail!("{RULE_ID} option partitionKeyExemptions: empty table name");
        }
        if entry.reason.trim().is_empty() {
            bail!("{RULE_ID} option partitionKeyExemptions: empty reason");
        }
        if !seen.insert(entry.table.to_ascii_lowercase()) {
            bail!(
                "{RULE_ID} option partitionKeyExemptions: duplicate entry {}",
                entry.table
            );
        }
    }
    Ok(())
}

fn distinct_allows(entries: &[AllowEntry]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for entry in entries {
        if entry.object.trim().is_empty() {
            bail!("{RULE_ID} option allow: empty object");
        }
        if entry.reason.trim().is_empty() {
            bail!("{RULE_ID} option allow: empty reason");
        }
        if !seen.insert(entry.object.clone()) {
            bail!("{RULE_ID} option allow: duplicate entry {}", entry.object);
        }
    }
    Ok(())
}
