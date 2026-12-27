use clap::CommandFactory;
use no_mistakes::cli_entry::Cli;
use std::process::ExitCode;

// Register only in the executable. Library and Node consumers own their allocator.
#[cfg(feature = "cli-jemalloc")]
#[global_allocator]
static ALLOCATOR: no_mistakes_invocation::platform::CliAllocator =
    no_mistakes_invocation::platform::CliAllocator;

pub(crate) fn cli_command() -> clap::Command {
    Cli::command()
}

fn main() -> ExitCode {
    use no_mistakes::cli_entry::invocation;

    let matches = cli_command().get_matches();
    let output = no_mistakes::invocation::CliErrorOutput::new(invocation::wants_json(&matches));
    let cli = <Cli as clap::FromArgMatches>::from_arg_matches(&matches)
        .unwrap_or_else(|error| error.exit());
    let result = invocation::ensure_root(&matches)
        .and_then(|()| invocation::run_with_output(cli, output.clone()));
    match result {
        Ok(code) => code,
        Err(error) => invocation::report_error(&error, &output),
    }
}

// Keep the binary test names used by subprocess filters and CI timings.
#[cfg(all(test, unix))]
mod invocation;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests.rs"]
mod diagnostics_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "main/diagnostics_args_tests/impacted_checks.rs"]
mod impacted_checks_args_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "main/help_text_tests.rs"]
mod help_text_tests;

#[cfg(all(test, feature = "cli-jemalloc"))]
#[test]
fn cli_allocator_preserves_aligned_data_grown_and_released_across_workers() {
    #[repr(align(128))]
    struct Entry(usize);

    let mut records = vec![Entry(0)];
    let records = std::thread::spawn(move || {
        records.extend((1..4096).map(Entry));
        records
    })
    .join()
    .expect("worker should grow the caller's allocation");
    assert!(records.as_ptr().is_aligned());
    assert!(records
        .iter()
        .enumerate()
        .all(|(index, entry)| entry.0 == index));
}
