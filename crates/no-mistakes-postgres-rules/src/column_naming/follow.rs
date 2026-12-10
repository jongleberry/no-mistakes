use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FollowEvidence {
    Leads,
    Unknown,
    DeadEnd,
}

pub(super) fn leads_to(
    catalog: &SchemaCatalog,
    table: &str,
    column: &str,
    targets: &[String],
) -> FollowEvidence {
    let mut stack = Vec::new();
    walk(catalog, table, column, targets, &mut stack)
}

fn walk(
    catalog: &SchemaCatalog,
    table: &str,
    column: &str,
    targets: &[String],
    stack: &mut Vec<(String, String)>,
) -> FollowEvidence {
    let pair = (table.to_string(), column.to_string());
    if stack.contains(&pair) {
        return FollowEvidence::DeadEnd;
    }
    stack.push(pair);
    let evidence = walk_relation(catalog, table, column, targets, stack);
    stack.pop();
    evidence
}

fn walk_relation(
    catalog: &SchemaCatalog,
    table: &str,
    column: &str,
    targets: &[String],
    stack: &mut Vec<(String, String)>,
) -> FollowEvidence {
    let Some(relation) = catalog.table(table) else {
        return if catalog.migration_anchor().is_some() {
            FollowEvidence::Unknown
        } else {
            FollowEvidence::DeadEnd
        };
    };
    let mut unknown = !catalog.shape_category_known(table, Category::Constraints);
    for foreign_key in &relation.foreign_keys {
        let Some(position) = foreign_key.columns.iter().position(|name| name == column) else {
            continue;
        };
        let evidence = foreign_evidence(catalog, foreign_key, position, targets, stack);
        match evidence {
            FollowEvidence::Leads => return FollowEvidence::Leads,
            FollowEvidence::Unknown => unknown = true,
            FollowEvidence::DeadEnd => {}
        }
    }
    if unknown {
        FollowEvidence::Unknown
    } else {
        FollowEvidence::DeadEnd
    }
}

fn foreign_evidence(
    catalog: &SchemaCatalog,
    foreign_key: &no_mistakes_postgres_engine::CatalogForeignKey,
    position: usize,
    targets: &[String],
    stack: &mut Vec<(String, String)>,
) -> FollowEvidence {
    if foreign_key.columns.len() == 1 {
        return if targets
            .iter()
            .any(|target| target == &foreign_key.referenced_table)
        {
            FollowEvidence::Leads
        } else {
            FollowEvidence::DeadEnd
        };
    }
    if targets
        .iter()
        .any(|target| target == &foreign_key.referenced_table)
    {
        return FollowEvidence::Leads;
    }
    foreign_key
        .referenced_columns
        .get(position)
        .map_or(FollowEvidence::DeadEnd, |referenced| {
            walk(
                catalog,
                &foreign_key.referenced_table,
                referenced,
                targets,
                stack,
            )
        })
}
