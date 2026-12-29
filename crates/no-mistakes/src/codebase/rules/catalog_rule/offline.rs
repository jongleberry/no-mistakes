use crate::config::v2::schema::RuleDef;

pub(crate) const LOCK_ORDERING_EVIDENCE_WARNING: &str = "postgres-lock-ordering skipped canonical-key ordering checks because PostgreSQL index evidence is unavailable; keeping SQL-only lock ordering checks";

const LOCK_EVIDENCE_WARNING: &str = "postgres-lock-written-rows-only skipped enabled rewrite checks because PostgreSQL row-security evidence is unavailable; supply --connection-env or schemaCatalogPath";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum OfflineOutcome {
    Continue { warning: Option<&'static str> },
    Skip,
}

pub(super) fn skip_offline(_effective: &mut RuleDef, _rule: &RuleDef) -> OfflineOutcome {
    OfflineOutcome::Skip
}

/// The rule's other checks do not need a catalog.
pub(super) fn keep_offline(_effective: &mut RuleDef, _rule: &RuleDef) -> OfflineOutcome {
    OfflineOutcome::Continue { warning: None }
}

pub(super) fn no_warning(_rule: &RuleDef) -> Option<&'static str> {
    None
}

pub(super) fn lock_written_rows_offline(
    _effective: &mut RuleDef,
    rule: &RuleDef,
) -> OfflineOutcome {
    OfflineOutcome::Continue {
        warning: lock_rewrite_evidence_warning(rule),
    }
}

pub(super) fn lock_rewrite_evidence_warning(rule: &RuleDef) -> Option<&'static str> {
    let missing = rule.options.get("checks").is_some_and(|checks| {
        ["redundant-subquery-lock", "prelock-to-read-prior-value"]
            .iter()
            .any(|name| {
                checks
                    .get(*name)
                    .and_then(serde_yaml::Value::as_str)
                    .is_some_and(|mode| mode != "ignore")
            })
    });
    missing.then_some(LOCK_EVIDENCE_WARNING)
}

pub(super) fn sql_shape_policy_offline(effective: &mut RuleDef, _rule: &RuleDef) -> OfflineOutcome {
    let Some(shapes) = effective
        .options
        .get("bannedShapes")
        .and_then(serde_yaml::Value::as_sequence)
    else {
        return OfflineOutcome::Skip;
    };
    let shapes: Vec<_> = shapes
        .iter()
        .filter(|shape| {
            shape.as_str().is_some_and(|shape| {
                !(crate::codebase::rules::rule_set::postgres()
                    .sql_shape_policy
                    .catalog_shapes_configured)(&[shape.to_owned()])
            })
        })
        .cloned()
        .collect();
    if shapes.is_empty() {
        return OfflineOutcome::Skip;
    }
    effective.options["bannedShapes"] = serde_yaml::Value::Sequence(shapes);
    OfflineOutcome::Continue {
        warning: Some(
            "postgres-sql-shape-policy skipped catalog-dependent shapes because PostgreSQL evidence is unavailable",
        ),
    }
}

pub(super) fn lock_ordering_offline(_effective: &mut RuleDef, _rule: &RuleDef) -> OfflineOutcome {
    OfflineOutcome::Continue {
        warning: Some(LOCK_ORDERING_EVIDENCE_WARNING),
    }
}

pub(super) fn required_predicates_offline(
    effective: &mut RuleDef,
    rule: &RuleDef,
) -> OfflineOutcome {
    if rule
        .options
        .get("partitionKeys")
        .and_then(serde_yaml::Value::as_str)
        != Some("require")
    {
        OfflineOutcome::Continue {
            warning: Some(
                "postgres-required-predicates used explicit requirements because PostgreSQL catalog evidence is unavailable",
            ),
        }
    } else if rule
        .options
        .get("relations")
        .and_then(serde_yaml::Value::as_sequence)
        .is_some_and(|relations| !relations.is_empty())
    {
        effective.options["partitionKeys"] = serde_yaml::Value::String("off".into());
        OfflineOutcome::Continue {
            warning: Some(
                "postgres-required-predicates skipped partitionKeys checks and used explicit requirements because PostgreSQL catalog evidence is unavailable",
            ),
        }
    } else {
        OfflineOutcome::Skip
    }
}

pub(super) fn duplicate_keyed_lookups_offline(
    _effective: &mut RuleDef,
    _rule: &RuleDef,
) -> OfflineOutcome {
    OfflineOutcome::Continue {
        warning: Some("postgres-no-duplicate-keyed-lookups skipped migration-derived view classification because PostgreSQL evidence is unavailable"),
    }
}

pub(super) fn json_relation_ids_offline(
    _effective: &mut RuleDef,
    rule: &RuleDef,
) -> OfflineOutcome {
    let has_key_column_map = rule
        .options
        .get("keyColumnMap")
        .and_then(serde_yaml::Value::as_mapping)
        .is_some_and(|map| !map.is_empty());
    let has_fingerprint_pattern = rule
        .options
        .get("fingerprintNamePattern")
        .is_some_and(|value| !value.is_null());
    if !has_key_column_map && !has_fingerprint_pattern {
        OfflineOutcome::Continue {
            warning: Some(
                "postgres-json-relation-ids used static key checks because PostgreSQL catalog evidence is unavailable",
            ),
        }
    } else {
        OfflineOutcome::Skip
    }
}
