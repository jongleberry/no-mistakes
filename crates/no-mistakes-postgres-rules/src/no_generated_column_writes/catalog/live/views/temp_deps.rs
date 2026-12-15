use super::lookup::{merge_possible_view, ordered_schemas};
use super::{view_identity, LiveTables};
use no_mistakes_postgres_sql::idents::relation_part_key;
use no_mistakes_postgres_sql::schema_state::SqlSchemaCreateView;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TempDepClass {
    Permanent,
    PossiblyTemp,
    DefiniteTemp,
}

pub(in super::super) fn schema_exists(tables: &LiveTables<'_>, schema: &str) -> bool {
    let prefix = format!("{schema}.");
    schema == "public"
        || tables.namespace.as_deref() == Some(schema)
        || tables.keys().any(|k| k.starts_with(&prefix))
        || tables.occupied_views.iter().any(|k| k.starts_with(&prefix))
}

pub(super) fn classify_view_temp_deps(
    view: &SqlSchemaCreateView,
    scope: Option<&SqlCreationNamespace>,
    has_temp_active: bool,
    has_live_temp: impl Fn(&str) -> bool,
    has_live_perm: impl Fn(&str) -> bool,
) -> TempDepClass {
    if view.materialized || view.name.schema.is_some() {
        return TempDepClass::Permanent;
    }
    let mut possible = false;
    for dep in &view.relations {
        if dep
            .schema
            .as_deref()
            .is_some_and(|s| relation_part_key(s) == "pg_temp")
        {
            return TempDepClass::DefiniteTemp;
        }
        if dep.schema.is_some() {
            continue;
        }
        let bare = relation_part_key(&dep.name);
        if !has_live_temp(&bare) {
            continue;
        }
        match scope {
            Some(SqlCreationNamespace::Ordered(raw))
                if raw
                    .iter()
                    .position(|s| s == "pg_temp")
                    .is_some_and(|p| p > 0) =>
            {
                let pg_pos = raw.iter().position(|s| s == "pg_temp").unwrap();
                if !raw[..pg_pos]
                    .iter()
                    .any(|s| has_live_perm(&format!("{s}.{bare}")))
                {
                    possible = true;
                }
            }
            Some(SqlCreationNamespace::Unresolved) => possible = true,
            _ => return TempDepClass::DefiniteTemp,
        }
    }
    if possible || (!view.dependencies_complete && has_temp_active) {
        TempDepClass::PossiblyTemp
    } else {
        TempDepClass::Permanent
    }
}

pub(in super::super) fn record_possibly_temp(
    tables: &mut LiveTables<'_>,
    bare: &str,
    scope: Option<&SqlCreationNamespace>,
) {
    if matches!(scope, Some(SqlCreationNamespace::Ordered(_))) {
        let schemas = ordered_schemas(scope);
        if !schemas.is_empty() {
            merge_possible_view(tables, bare, &schemas);
        } else {
            tables.occupied_views.insert(bare.to_owned());
            tables.ordered_view_schemas.remove(bare);
        }
    } else if let Some(schema) = scope
        .and_then(|s| s.schema(tables.namespace.as_deref()))
        .filter(|s| *s != "pg_temp")
        .map(str::to_owned)
    {
        merge_possible_view(tables, bare, &[schema]);
    } else {
        tables.occupied_views.insert(bare.to_owned());
        tables.ordered_view_schemas.remove(bare);
    }
}

pub(super) fn apply_create_view(
    tables: &mut LiveTables<'_>,
    view: &SqlSchemaCreateView,
    scope: Option<&SqlCreationNamespace>,
    temp_active: &mut bool,
) {
    let has_temp_active = *temp_active
        || tables.keys().any(|k| k.starts_with("pg_temp."))
        || tables
            .occupied_views
            .iter()
            .any(|k| k.starts_with("pg_temp."));
    let temp_dep = if view.temporary {
        TempDepClass::DefiniteTemp
    } else {
        classify_view_temp_deps(
            view,
            scope,
            has_temp_active,
            |b| {
                let k = format!("pg_temp.{b}");
                tables.contains_key(&k) || tables.occupied_views.contains(&k)
            },
            |k| tables.contains_key(k) || tables.occupied_views.contains(k),
        )
    };
    let bare = relation_part_key(&view.name.name);
    if temp_dep == TempDepClass::DefiniteTemp {
        *temp_active = true;
        tables.occupied_views.insert(format!("pg_temp.{bare}"));
        return;
    }
    if temp_dep == TempDepClass::PossiblyTemp {
        record_possibly_temp(tables, &bare, scope);
        return;
    }
    let key = view_identity(&view.name, scope, tables.namespace.as_deref());
    if !view.temporary && view.name.schema.is_none() {
        if let Some(SqlCreationNamespace::Ordered(raw_schemas)) = scope {
            if raw_schemas.first().map(String::as_str) == Some("pg_temp") && has_temp_active {
                *temp_active = true;
                tables.occupied_views.insert(format!("pg_temp.{key}"));
                return;
            }
            let pg_pos = raw_schemas.iter().position(|s| s == "pg_temp");
            let mut schemas = ordered_schemas(scope);
            if !schemas.is_empty() {
                if !view.replace {
                    schemas.retain(|s| !tables.occupied_views.contains(&format!("{s}.{key}")));
                }
                if schemas.len() == 1 {
                    let target = &schemas[0];
                    let t_pos = raw_schemas.iter().position(|s| s == target);
                    let temp_competes = pg_pos.is_some_and(|p| {
                        t_pos.is_none_or(|t| p < t) || !schema_exists(tables, target)
                    });
                    if !temp_competes {
                        tables.occupied_views.insert(format!("{target}.{key}"));
                        return;
                    }
                }
                if !schemas.is_empty() {
                    merge_possible_view(tables, &key, &schemas);
                }
                return;
            }
        }
    }
    if key.starts_with("pg_temp.") {
        *temp_active = true;
    }
    tables.occupied_views.insert(key);
}
