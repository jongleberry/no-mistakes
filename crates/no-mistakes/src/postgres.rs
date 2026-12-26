mod lock_inventory;
mod parse_sql;
use anyhow::Result;
use clap::{Args, Subcommand};
use no_mistakes::postgres_catalog::{
    generate_markdown, generate_to, PostgresCatalogCoverage, PostgresCatalogFormat,
    PostgresCatalogOptions,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Args)]
pub struct PostgresArgs {
    #[command(subcommand)]
    command: PostgresCommand,
}
#[derive(Subcommand)]
enum PostgresCommand {
    /// Read a SQL source object or array from JSON stdin and emit PostgreSQL facts as JSON.
    ParseSql,
    /// Inventory PostgreSQL locks and maintain a shrinking baseline.
    LockInventory(lock_inventory::LockInventoryArgs),
    /// Generate a schema catalog from a live PostgreSQL schema.
    Catalog {
        #[arg(long)]
        connection_env: String,
        #[arg(long)]
        schema: String,
        /// `complete` carries every fact; `ordering` only what conflict and lock ordering need.
        #[arg(long, value_enum, default_value_t)]
        coverage: PostgresCatalogCoverage,
        /// Include explicit schema/relations evidence for these search_path schemas.
        #[arg(long = "search-path-schema")]
        search_path_schemas: Vec<String>,
        /// Record this name as `currentDatabase` instead of the connected database's name.
        #[arg(long, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        current_database: Option<String>,
        /// Write a JSON catalog or a Markdown schema reference.
        #[arg(long, value_enum, default_value_t)]
        format: PostgresCatalogFormat,
        #[arg(long)]
        output: PathBuf,
    },
}
pub fn run(args: PostgresArgs) -> Result<ExitCode> {
    let (connection_env, schema, coverage, search_path_schemas, current_database, format, output) =
        match args.command {
            PostgresCommand::ParseSql => return parse_sql::run(),
            PostgresCommand::LockInventory(args) => return lock_inventory::run(args),
            PostgresCommand::Catalog {
                connection_env,
                schema,
                coverage,
                search_path_schemas,
                current_database,
                format,
                output,
            } => (
                connection_env,
                schema,
                coverage,
                search_path_schemas,
                current_database,
                format,
                output,
            ),
        };
    let options = PostgresCatalogOptions {
        connection_env,
        schema,
        coverage,
        search_path_schemas,
        current_database,
    };
    match format {
        PostgresCatalogFormat::Json => {
            generate_to(&options, &output)?;
        }
        PostgresCatalogFormat::Markdown => {
            generate_markdown(&options, Some(&output))?;
        }
    }
    Ok(ExitCode::SUCCESS)
}
