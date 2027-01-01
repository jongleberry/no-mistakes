use anyhow::{Context, Result};
use no_mistakes::cli::print_json;
use no_mistakes::codebase::postgres::{
    parse_postgres_source, try_parse_postgres_sources, PostgresSqlSource,
};
use serde::Deserialize;
use std::io;
use std::process::ExitCode;

#[derive(Deserialize)]
#[serde(untagged)]
enum Sources {
    Single(PostgresSqlSource),
    Batch(Vec<PostgresSqlSource>),
}

pub(super) fn run() -> Result<ExitCode> {
    let input = serde_json::from_reader(io::stdin().lock())
        .context("expected a JSON object with sql and optional fileName or an array of these objects on stdin")?;
    match input {
        Sources::Single(source) => print_json(&parse_postgres_source(&source)),
        Sources::Batch(sources) => print_json(&try_parse_postgres_sources(&sources)?),
    }
    Ok(ExitCode::SUCCESS)
}
