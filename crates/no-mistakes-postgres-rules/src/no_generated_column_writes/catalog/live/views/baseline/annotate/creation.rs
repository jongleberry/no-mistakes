use super::{
    classify_view_temp_deps, is_pg_temp, relation_part_key, view_identity, Annotated, BTreeMap,
    BTreeSet, SqlCreationNamespace, TableNonViewState, TempDepClass,
};
pub(super) fn annotate_create(
    view: &no_mistakes_postgres_sql::schema_state::SqlSchemaCreateView,
    (scope, declared, created, baseline_tables, non_view): (
        Option<&SqlCreationNamespace>,
        Option<&str>,
        &mut BTreeSet<String>,
        &BTreeSet<String>,
        &mut TableNonViewState,
    ),
    (live_temp, live_temp_tables, temp_active): (
        &mut BTreeSet<String>,
        &BTreeMap<String, bool>,
        &mut bool,
    ),
    out: &mut Annotated<'_>,
) {
    let bare = relation_part_key(&view.name.name);
    let active = *temp_active || !live_temp.is_empty() || !live_temp_tables.is_empty();
    let dep = if view.temporary {
        TempDepClass::DefiniteTemp
    } else {
        classify_view_temp_deps(
            view,
            scope,
            active,
            |b| live_temp.contains(b) || live_temp_tables.contains_key(b),
            |k| created.contains(k) || non_view.known.contains(k) || baseline_tables.contains(k),
        )
    };
    let ord_temp = view.name.schema.is_none()
        && *temp_active
        && matches!(scope, Some(SqlCreationNamespace::Ordered(r)) if r.first().map(String::as_str) == Some("pg_temp"));
    let ns_temp =
        view.name.schema.is_none() && scope.and_then(|s| s.schema(declared)) == Some("pg_temp");
    if dep == TempDepClass::PossiblyTemp && !ord_temp && !ns_temp {
        out.possibly_temp = true;
        return;
    }
    out.targets_temp = dep == TempDepClass::DefiniteTemp
        || is_pg_temp(view.name.schema.as_deref())
        || ord_temp
        || ns_temp;
    if out.targets_temp {
        *temp_active = true;
        live_temp.insert(bare);
    } else {
        let key = view_identity(&view.name, scope, declared);
        out.created_fresh = non_view.clear_key(&key);
        created.insert(key);
    }
}
