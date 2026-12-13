use super::type_owner;
use crate::catalog::{column::ObservedColumnType, snapshot::SnapshotColumn};
use no_mistakes_postgres_sql::schema_state::{
    catalog_name_for_display_type, is_catalog_builtin_type_name,
};
use no_mistakes_postgres_sql::{decoded_parts, may_name_generated_array};
use no_mistakes_postgres_sql::{schema_state::PossibleTypeSchemas, SchemaColumn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::catalog::supplement) enum TypeComparison {
    Same,
    Unresolved,
    Different,
}

pub(in crate::catalog::supplement) fn reconcile_type(
    column: &SchemaColumn,
    replayed: &mut SnapshotColumn,
    observed: &SnapshotColumn,
    scopes: (Option<&str>, Option<&str>),
) -> TypeComparison {
    use TypeComparison::{Different, Same, Unresolved};
    match column
        .type_uncertainty
        .as_ref()
        .map(|uncertainty| &uncertainty.possible_schemas)
    {
        Some(PossibleTypeSchemas::ShadowedEnum(_)) => {
            if type_owner::reconcile(column, replayed, observed, scopes) {
                return if replayed.type_uncertainty.is_none() {
                    Same
                } else {
                    Unresolved
                };
            }
        }
        Some(PossibleTypeSchemas::Unresolved(path)) => {
            let comparison = compare_unresolved_type(
                &replayed.data_type,
                &observed.data_type,
                path.as_deref(),
                scopes.0,
            );
            match comparison {
                Same => {
                    replayed.type_uncertainty = None;
                    replayed.data_type.clone_from(&observed.data_type);
                    if column.authored_comment_at().is_none() {
                        replayed.comment.clone_from(&observed.comment);
                    }
                }
                Unresolved => {
                    replayed.database_type = Some(ObservedColumnType {
                        data_type: observed.data_type.clone(),
                        comment: observed.comment.clone(),
                    });
                }
                Different => {}
            }
            return comparison;
        }
        None => {
            if let Some(matches) = column.domain_type.as_deref().and_then(|domain| {
                matches_proven_domain_type(domain, &observed.data_type, scopes.0)
            }) {
                return if matches { Same } else { Different };
            }
        }
    }
    if equivalent_type(&replayed.data_type, &observed.data_type) {
        Same
    } else {
        Different
    }
}

fn matches_proven_domain_type(
    domain: &str,
    observed: &str,
    observed_schema: Option<&str>,
) -> Option<bool> {
    let domain_base = domain.strip_suffix("[]");
    let observed_base = observed.strip_suffix("[]");
    if domain_base.is_some() != observed_base.is_some() {
        return Some(false);
    }
    let observed = observed_base.unwrap_or(observed);
    let bound = decoded_parts(domain_base.unwrap_or(domain));
    // Catalog generation resolves bare types with pg_catalog before the selected schema.
    match decoded_parts(observed).as_slice() {
        [name]
            if !is_catalog_builtin_type_name(name)
                && !is_catalog_builtin_type_name(catalog_name_for_display_type(observed)) =>
        {
            observed_schema.map(|schema| bound == [schema, name.as_str()])
        }
        [schema, name] => Some(bound == [schema.as_str(), name.as_str()]),
        _ => Some(false),
    }
}

pub(super) fn compare_unresolved_type(
    authored: &str,
    observed: &str,
    authored_search_path: Option<&[String]>,
    observed_schema: Option<&str>,
) -> TypeComparison {
    use TypeComparison::{Different, Same, Unresolved};
    if authored != observed && equivalent_type(authored, observed) {
        return Same;
    }
    let authored_array = authored.strip_suffix("[]");
    let observed_array = observed.strip_suffix("[]");
    let authored = decoded_parts(authored_array.unwrap_or(authored));
    let observed_base = observed_array.unwrap_or(observed);
    let observed = decoded_parts(observed_base);
    let (Some((authored, authored_owner)), Some((observed, observed_owner))) =
        (authored.split_last(), observed.split_last())
    else {
        return Different;
    };
    // An earlier schema can contain a same-named type outside the replayed SQL.
    let observed_scope = |schema: &str| {
        let Some(search_path) = authored_search_path else {
            // Replay uses public for placement. The session default can also name the role's schema.
            return (schema == "public").then_some(true);
        };
        match search_path.first() {
            Some(first) if first == schema => Some(true),
            _ if !matches!(schema, "pg_catalog" | "pg_temp")
                && !search_path
                    .iter()
                    .any(|candidate| candidate == schema || candidate == "$user") =>
            {
                Some(false)
            }
            _ => None,
        }
    };
    // The catalog renders types with pg_catalog first on its search path.
    let observed_alias = catalog_name_for_display_type(observed_base);
    let observed_element = if observed_alias == observed_base {
        observed
    } else {
        observed_alias
    };
    let observed_schema =
        if observed_owner.is_empty() && is_catalog_builtin_type_name(observed_element) {
            Some("pg_catalog")
        } else {
            observed_schema
        };
    let same_scope = match (authored_owner, observed_owner) {
        ([], []) => observed_schema.and_then(observed_scope),
        ([], [schema]) => observed_scope(schema),
        ([schema], []) => observed_schema.map(|observed| schema == observed),
        ([authored], [observed]) => Some(authored == observed),
        _ => Some(false),
    };
    if same_scope == Some(false) {
        return Different;
    }
    match (authored_array.is_some(), observed_array.is_some()) {
        (false, true) if may_name_generated_array(authored, observed_element) => Unresolved,
        (true, false) if may_name_generated_array(observed, authored) => Unresolved,
        (false, false) | (true, true) if authored == observed && same_scope == Some(true) => Same,
        (false, false) | (true, true) if authored == observed => Unresolved,
        _ => Different,
    }
}

pub(in crate::catalog::supplement) fn equivalent_type(left: &str, right: &str) -> bool {
    left == right
        || comparable_catalog_type(left) == comparable_catalog_type(right)
        || (left == "bigint" && right == "pg_catalog.int8")
        || (right == "bigint" && left == "pg_catalog.int8")
}

fn comparable_catalog_type(value: &str) -> &str {
    let Some(stripped) = value.strip_prefix("pg_catalog.") else {
        return value;
    };
    if is_catalog_builtin_type_name(stripped.trim_end_matches("[]")) {
        stripped
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
