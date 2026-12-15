use super::{is_pg_temp, relation_part_key, BTreeSet, SqlCreationNamespace, SqlQualifiedName};
pub(in super::super) enum TempResolution {
    DefiniteTemp,
    AmbiguousEarlier(Vec<String>),
    Permanent,
}

pub(in super::super) fn temp_resolution(
    name: &SqlQualifiedName,
    scope: Option<&SqlCreationNamespace>,
    live_temp: &BTreeSet<String>,
    created: &BTreeSet<String>,
) -> TempResolution {
    if is_pg_temp(name.schema.as_deref()) {
        return TempResolution::DefiniteTemp;
    }
    let bare = relation_part_key(&name.name);
    if name.schema.is_some() || !live_temp.contains(&bare) {
        return TempResolution::Permanent;
    }
    if let Some(SqlCreationNamespace::Ordered(schemas)) = scope {
        if let Some(pg_pos) = schemas.iter().position(|s| s == "pg_temp") {
            let earlier: Vec<_> = schemas[..pg_pos]
                .iter()
                .filter(|&s| s != "pg_temp")
                .cloned()
                .collect();
            if earlier
                .iter()
                .any(|s| created.contains(&format!("{s}.{bare}")))
            {
                return TempResolution::Permanent;
            }
            return if earlier.is_empty() {
                TempResolution::DefiniteTemp
            } else {
                TempResolution::AmbiguousEarlier(earlier)
            };
        }
    }
    TempResolution::DefiniteTemp
}
