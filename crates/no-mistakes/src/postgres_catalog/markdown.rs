//! Project the generated catalog into a human-readable schema reference.
mod page;

use anyhow::Result;
use page::{code, expression, text, Page};
use serde_json::Value;

pub(super) fn render(catalog: &Value) -> Result<String> {
    let arena = comrak::Arena::new();
    let page = Page::new(&arena);
    page.heading(1, [text("Schema "), code(field(catalog, "schema"))]);
    page.paragraph([
        text("Database "),
        code(field(catalog, "currentDatabase")),
        text(" · Coverage "),
        code(field(catalog, "coverage")),
    ]);
    let extensions = entries(&catalog["extensions"]);
    if extensions.clone().next().is_some() {
        page.heading(2, [text("Extensions")]);
        page.table(
            ["Extension", "Schema", "Version"],
            extensions.map(|(name, extension)| {
                [
                    code(name),
                    code(field(extension, "schema")),
                    code(field(extension, "version")),
                ]
            }),
        );
    }
    table_sections(&page, &catalog["tables"]);
    view_sections(&page, &catalog["views"]);
    let enums = entries(&catalog["enums"]);
    if enums.clone().next().is_some() {
        page.heading(2, [text("Enums")]);
        page.table(
            ["Type", "Values"],
            enums.map(|(name, enum_type)| {
                let values = strings(&enum_type["values"])
                    .map(|label| format!("'{}'", label.replace('\'', "''")))
                    .collect::<Vec<_>>()
                    .join(", ");
                [code(name), code(values)]
            }),
        );
    }
    definition_sections(&page, 2, "Routines", &catalog["functions"]);
    page.finish()
}

fn table_sections(page: &Page<'_>, tables: &Value) {
    let tables = entries(tables);
    if tables.clone().next().is_none() {
        return;
    }
    page.heading(2, [text("Tables")]);
    for (name, table) in tables {
        page.heading(3, [code(name)]);
        page.paragraph([text(field(table, "relationKind"))]);
        comment(page, table);
        if let Some(key) = table["physicalPartition"]["key"].as_str() {
            page.paragraph([text("Partition key "), expression(key)]);
        }
        let columns = columns(table);
        if !columns.is_empty() {
            page.table(
                [
                    "Column",
                    "Type",
                    "Nullable",
                    "Default",
                    "Generated expression",
                    "Identity",
                    "Collation",
                    "Comment",
                ],
                columns.into_iter().map(|(name, column)| {
                    [
                        code(name),
                        code(field(column, "dataType")),
                        text(if column["nullable"] == true {
                            "Yes"
                        } else {
                            "No"
                        }),
                        expression(field(column, "defaultExpression")),
                        expression(field(column, "generatedExpression")),
                        text(match field(column, "identity") {
                            "a" => "Always",
                            "d" => "By default",
                            _ => "",
                        }),
                        code(field(column, "collation")),
                        text(field(column, "comment")),
                    ]
                }),
            );
        }
        constraints(page, table);
        definition_sections(page, 4, "Indexes", &table["indexes"]);
        definition_sections(page, 4, "Triggers", &table["triggers"]);
    }
}

fn view_sections(page: &Page<'_>, views: &Value) {
    let views = entries(views);
    if views.clone().next().is_none() {
        return;
    }
    page.heading(2, [text("Views")]);
    for (name, view) in views {
        page.heading(3, [code(name)]);
        if view["materialized"] == true {
            page.paragraph([text("Materialized view")]);
        }
        comment(page, view);
        let columns = columns(view);
        if !columns.is_empty() {
            page.table(
                ["Column", "Type"],
                columns
                    .into_iter()
                    .map(|(name, column)| [code(name), code(field(column, "dataType"))]),
            );
        }
        page.sql(field(view, "definition"));
        definition_sections(page, 4, "Indexes", &view["indexes"]);
    }
}

fn constraints(page: &Page<'_>, table: &Value) {
    if let Some(primary_key) = table["primaryKey"]["definition"].as_str() {
        page.heading(4, [text("Primary key")]);
        page.sql(primary_key);
    }
    let unique = entries(&table["uniqueConstraints"]);
    if unique.clone().next().is_some() {
        page.heading(4, [text("Unique constraints")]);
        page.table(
            ["Constraint", "Columns"],
            unique.map(|(name, constraint)| {
                let columns = strings(&constraint["columns"])
                    .collect::<Vec<_>>()
                    .join(", ");
                [code(name), code(columns)]
            }),
        );
    }
    definition_sections(page, 4, "Foreign keys", &table["foreignKeys"]);
    definition_sections(page, 4, "Check constraints", &table["checkConstraints"]);
}

fn definition_sections(page: &Page<'_>, level: u8, title: &'static str, definitions: &Value) {
    let definitions = entries(definitions);
    if definitions.clone().next().is_some() {
        page.heading(level, [text(title)]);
        for (name, definition) in definitions {
            page.heading(level + 1, [code(name)]);
            page.sql(field(definition, "definition"));
        }
    }
}

fn comment(page: &Page<'_>, object: &Value) {
    if let Some(comment) = object["comment"].as_str() {
        page.paragraph([text(comment)]);
    }
}

fn entries(value: &Value) -> impl Iterator<Item = (&str, &Value)> + Clone {
    value
        .as_object()
        .into_iter()
        .flat_map(|object| object.iter())
        .map(|(key, value)| (key.as_str(), value))
}

fn columns(relation: &Value) -> Vec<(&str, &Value)> {
    let mut columns: Vec<_> = entries(&relation["columns"]).collect();
    columns.sort_by_key(|(_, column)| column["ordinalPosition"].as_u64());
    columns
}

fn field<'a>(object: &'a Value, key: &str) -> &'a str {
    object[key].as_str().unwrap_or_default()
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}
