use super::{compile_patterns, Compiled, ObjectKind, Options, RULE_ID};
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef, SchemaCatalog};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};

pub struct Evaluation {
    pub findings: Vec<RuleFinding>,
    pub used_exempt_column_name_patterns: Vec<bool>,
}

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog) -> Evaluation {
    let mut findings = Vec::new();
    let mut used_exempt_column_name_patterns =
        vec![false; compiled.exempt_column_name_patterns.len()];
    let tables = compiled.objects.contains(&ObjectKind::Table);
    let columns = compiled.objects.contains(&ObjectKind::Column);
    if tables || columns {
        for table in catalog.logical_tables() {
            if tables
                && catalog.shape_relation_comment_known(&table.name)
                && catalog.shape_category_known(
                    &table.name,
                    no_mistakes_postgres_engine::SchemaCoverageCategory::TableComments,
                )
            {
                push(
                    &mut findings,
                    compiled,
                    CatalogObjectRef::Table(table.name.clone()),
                    "table",
                    "TABLE",
                    table.comment.as_deref(),
                );
            }
            if columns {
                for column in &table.columns {
                    // Ordering-coverage rows never carry comments, so a missing
                    // comment on a purely ordering-sourced column is unknown
                    // rather than absent.
                    if catalog.shape_ordering_column(&table.name, &column.name) {
                        continue;
                    }
                    if catalog.shape_column_comment_known(&table.name, &column.name)
                        && column_selected(&compiled.column_name_patterns, &column.name)
                        && comment_text(column.comment.as_deref(), compiled.min_length).is_some()
                    {
                        let mut suppressed = false;
                        for (used, pattern) in used_exempt_column_name_patterns
                            .iter_mut()
                            .zip(&compiled.exempt_column_name_patterns)
                        {
                            if pattern.is_match(&column.name) {
                                *used = true;
                                suppressed = true;
                            }
                        }
                        if !suppressed {
                            push(
                                &mut findings,
                                compiled,
                                CatalogObjectRef::Column {
                                    table: table.name.clone(),
                                    column: column.name.clone(),
                                },
                                "column",
                                "COLUMN",
                                column.comment.as_deref(),
                            );
                        }
                    }
                }
            }
        }
    }
    if compiled.objects.contains(&ObjectKind::View) {
        for view in catalog
            .views()
            .filter(|view| !view.materialized && catalog.shape_relation_comment_known(&view.name))
        {
            push(
                &mut findings,
                compiled,
                CatalogObjectRef::View(view.name.clone()),
                "view",
                "VIEW",
                view.comment.as_deref(),
            );
        }
    }
    if compiled.objects.contains(&ObjectKind::MaterializedView) {
        for view in catalog
            .views()
            .filter(|view| view.materialized && catalog.shape_relation_comment_known(&view.name))
        {
            push(
                &mut findings,
                compiled,
                CatalogObjectRef::MaterializedView(view.name.clone()),
                "materialized view",
                "MATERIALIZED VIEW",
                view.comment.as_deref(),
            );
        }
    }
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .apply_objects(&compiled.schema_catalog_path, findings);
    sort_findings(&mut findings);
    Evaluation {
        findings,
        used_exempt_column_name_patterns,
    }
}

pub fn first_unknown_comment<'a>(
    catalog: &'a SchemaCatalog,
    options: &Options,
) -> Option<&'a no_mistakes_postgres_sql::SchemaProvenance> {
    let objects = super::compile_objects(options.objects.as_deref()).ok()?;
    if !objects.contains(&ObjectKind::Column) {
        return None;
    }
    let patterns = compile_patterns("columnNamePatterns", &options.column_name_patterns).ok()?;
    let exemptions = compile_patterns(
        "exemptColumnNamePatterns",
        &options.exempt_column_name_patterns,
    )
    .ok()?;
    catalog
        .logical_tables()
        .flat_map(|table| {
            table.columns.iter().filter_map(|column| {
                catalog
                    .unknown_shape_column_comment(&table.name, &column.name)
                    .filter(|_| {
                        column_selected(&patterns, &column.name)
                            && !exemptions
                                .iter()
                                .any(|pattern| pattern.is_match(&column.name))
                    })
            })
        })
        .min()
}

fn column_selected(patterns: &[regex::Regex], name: &str) -> bool {
    patterns.is_empty() || patterns.iter().any(|pattern| pattern.is_match(name))
}

fn push(
    findings: &mut Vec<(CatalogObjectRef, RuleFinding)>,
    compiled: &Compiled,
    object: CatalogObjectRef,
    subject: &str,
    sql_target: &str,
    comment: Option<&str>,
) {
    let Some(text) = comment_text(comment, compiled.min_length) else {
        return;
    };
    let finding = catalog_finding(
        RULE_ID,
        &compiled.schema_catalog_path,
        &object,
        &text
            .replace("{subject}", subject)
            .replace("{target}", sql_target),
    );
    findings.push((object, finding));
}

fn comment_text(comment: Option<&str>, min_length: u64) -> Option<String> {
    let trimmed = comment.unwrap_or("").trim();
    let length = trimmed.chars().count() as u64;
    let remedy = format!(
        " Add COMMENT ON {{target}} with at least {min_length} characters so agents know what the object is for."
    );
    if length == 0 {
        Some(format!("{{subject}} has no COMMENT ON {{target}}.{remedy}"))
    } else if length < min_length {
        Some(format!(
            "{{subject}} comment is shorter than {min_length} characters.{remedy}"
        ))
    } else {
        None
    }
}
