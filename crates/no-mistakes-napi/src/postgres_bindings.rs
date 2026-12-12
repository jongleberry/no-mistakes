pub(crate) fn generate_postgres_catalog_json_impl(
    mut input: serde_json::Value,
) -> napi::Result<String> {
    use no_mistakes::postgres_catalog::{
        generate, generate_markdown, generate_to, PostgresCatalogFormat, PostgresCatalogOptions,
    };
    use std::path::PathBuf;

    let output: Option<PathBuf> = input
        .as_object_mut()
        .and_then(|fields| fields.remove("output"))
        .map(options::parse_options_value)
        .transpose()?;
    let format = input
        .as_object_mut()
        .and_then(|fields| fields.remove("format"))
        .map(options::parse_options_value::<PostgresCatalogFormat>)
        .transpose()?
        .unwrap_or_default();
    let options = options::parse_options_value::<PostgresCatalogOptions>(input)?;
    if matches!(format, PostgresCatalogFormat::Markdown) {
        let markdown =
            generate_markdown(&options, output.as_deref()).map_err(options::to_napi_error)?;
        return Ok(serde_json::Value::String(markdown).to_string());
    }
    let catalog = match output {
        Some(path) => generate_to(&options, &path),
        None => generate(&options),
    }
    .map_err(options::to_napi_error)?;
    Ok(catalog.to_string())
}
json_binding!(
    generate_postgres_catalog_json,
    "generatePostgresCatalogJson",
    generate_postgres_catalog_json_impl
);

pub(crate) fn postgres_lock_inventory_json_impl(
    options: serde_json::Value,
) -> napi::Result<String> {
    let options = options::parse_options_value::<
        no_mistakes::postgres_lock_inventory::PostgresLockInventoryOptions,
    >(options)?;
    let report =
        no_mistakes::postgres_lock_inventory::run(&options).map_err(options::to_napi_error)?;
    serde_json::to_string(&report).map_err(|error| options::to_napi_error(error.into()))
}
json_binding!(
    postgres_lock_inventory_json,
    "postgresLockInventoryJson",
    postgres_lock_inventory_json_impl
);

#[cfg(test)]
#[path = "lock_inventory_tests.rs"]
mod lock_inventory_tests;
