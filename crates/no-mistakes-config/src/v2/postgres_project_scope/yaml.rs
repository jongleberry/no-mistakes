use crate::v2::schema::RuleOptions;
use anyhow::{bail, Result};

use super::super::analysis_policy::{canonical_sql_policy, project_sql_policy, sql_policy_rule};
pub(super) fn string_list(
    value: Option<&RuleOptions>,
    rule: &str,
    key: &str,
) -> Result<Vec<String>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let Some(items) = value.as_sequence() else {
        bail!("{rule} options.{key} must be a list of globs");
    };
    items
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow::anyhow!("{rule} options.{key} must be a list of globs"))
        })
        .collect()
}

/// Catalog-only rules deny unknown fields and only read `schemaCatalogPath`.
pub(super) fn write_catalog_only(rule: &str, options: &mut RuleOptions, path: &str) -> bool {
    if !matches!(
        rule,
        "postgres-column-naming"
            | "postgres-key-column-types"
            | "postgres-column-check-constraints"
            | "postgres-polymorphic-target"
            | "postgres-relational-storage"
    ) {
        return false;
    }
    if !path.is_empty() {
        options["schemaCatalogPath"] = path.into();
    }
    true
}

pub(super) fn write_embedded_catalog(rule: &str, options: &mut RuleOptions, path: &str) {
    if !path.is_empty()
        && (rule != "postgres-no-duplicate-keyed-lookups" || options.contains_key("views"))
    {
        options["schemaCatalogPath"] = path.into();
    }
}

/// Rewrite the repository-relative globs of a rule that repeat a project root.
pub(super) fn literal_project_roots(map: &mut RuleOptions, scope: &super::Scope) {
    for (key, allowed) in [
        ("include", scope.option_includes.as_slice()),
        ("exclude", &[]),
        ("sqlInclude", scope.sql_include.as_slice()),
    ] {
        let Some(items) = map.get_mut(key) else {
            continue;
        };
        let Some(sequence) = items.as_sequence() else {
            continue;
        };
        let rewritten: RuleOptions = sequence
            .map(|item| match item.as_str() {
                Some(pattern) => {
                    super::narrow::literal_project_root(&scope.roots, pattern, allowed).into()
                }
                None => item.clone(),
            })
            .collect();
        *items = rewritten;
    }
}

pub(super) fn set_unanalyzable(map: &mut RuleOptions, rule: &str, value: &str) {
    let value = if sql_policy_rule(rule) {
        project_sql_policy(value)
            .map(|policy| canonical_sql_policy(rule, policy))
            .unwrap_or(value)
    } else {
        value
    };
    map["unanalyzableSql"] = value.into();
}
