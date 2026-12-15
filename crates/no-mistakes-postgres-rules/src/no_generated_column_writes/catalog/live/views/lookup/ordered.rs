use super::{LiveTables, ViewRemoval};

pub(super) fn remove_ordered(
    tables: &mut LiveTables<'_>,
    schemas: &[String],
    bare: &str,
) -> Option<ViewRemoval> {
    let temp_key = format!("pg_temp.{bare}");
    let explicit_temp = schemas.iter().any(|s| s == "pg_temp");
    if !explicit_temp && tables.occupied_views.remove(&temp_key) {
        return Some(ViewRemoval::Definite(temp_key));
    }
    let mut first_def: Option<(usize, String, Option<String>)> = None;
    let mut first_cand: Option<usize> = None;
    for (idx, part) in schemas.iter().enumerate() {
        if part == "pg_temp" {
            if first_def.is_none() && tables.occupied_views.contains(&temp_key) {
                first_def = Some((idx, temp_key.clone(), None));
            }
            continue;
        }
        if first_def.is_none() {
            let cand_key = format!("{part}.{bare}");
            if tables.occupied_views.contains(&cand_key) {
                first_def = Some((idx, cand_key, Some(part.clone())));
            }
        }
        if first_cand.is_none()
            && tables
                .ordered_view_schemas
                .get(bare)
                .is_some_and(|cands| cands.contains(part))
        {
            first_cand = Some(idx);
        }
    }
    if let Some((def_idx, ref def_key, _)) = first_def {
        if first_cand.is_none_or(|cand_idx| def_idx < cand_idx) {
            tables.occupied_views.remove(def_key);
            return Some(ViewRemoval::Definite(def_key.clone()));
        }
    }
    first_cand?;
    let stop = first_def.as_ref().map_or(schemas.len(), |(idx, _, _)| *idx);
    let prefix: Vec<String> = schemas[..stop]
        .iter()
        .filter(|s| s.as_str() != "pg_temp")
        .cloned()
        .collect();
    let (mut matched, mut remaining) = {
        let cands = tables.ordered_view_schemas.get(bare)?;
        cands
            .iter()
            .cloned()
            .partition::<Vec<_>, _>(|c| prefix.contains(c))
    };
    if let Some((_, def_key, Some(def_schema))) = first_def {
        let def_was_candidate = tables
            .ordered_view_schemas
            .get(bare)
            .is_some_and(|cands| cands.contains(&def_schema));
        if remaining.is_empty() && !def_was_candidate {
            tables.occupied_views.remove(bare);
            tables.ordered_view_schemas.remove(bare);
            return Some(ViewRemoval::Possible {
                matched,
                exhausted: true,
            });
        }
        tables.occupied_views.remove(&def_key);
        tables.occupied_views.insert(bare.to_owned());
        if !remaining.contains(&def_schema) {
            remaining.push(def_schema.clone());
        }
        if !matched.contains(&def_schema) {
            matched.push(def_schema);
        }
        tables
            .ordered_view_schemas
            .insert(bare.to_owned(), remaining);
        return Some(ViewRemoval::Possible {
            matched,
            exhausted: false,
        });
    }
    let exhausted = remaining.is_empty();
    if exhausted {
        tables.occupied_views.remove(bare);
        tables.ordered_view_schemas.remove(bare);
    } else {
        tables
            .ordered_view_schemas
            .insert(bare.to_owned(), remaining);
    }
    Some(ViewRemoval::Possible { matched, exhausted })
}
