use super::super::render::to_compact_json;
use super::{batch_report, compute_many_with_config, compute_with_config, ResolveCheckArgs};
use anyhow::Result;
use std::path::Path;

pub fn run_compact_json(args: ResolveCheckArgs) -> Result<String> {
    run_compact_json_with_config(args, None)
}

pub fn run_compact_json_with_config(
    args: ResolveCheckArgs,
    config: Option<&Path>,
) -> Result<String> {
    if args.files.len() == 1 {
        to_compact_json(&compute_with_config(&args, config)?)
    } else {
        to_compact_json(&batch_report(compute_many_with_config(&args, config)?))
    }
}

pub fn run_compact_json_batch(args: ResolveCheckArgs) -> Result<String> {
    run_compact_json_batch_with_config(args, None)
}

pub fn run_compact_json_batch_with_config(
    args: ResolveCheckArgs,
    config: Option<&Path>,
) -> Result<String> {
    to_compact_json(&batch_report(compute_many_with_config(&args, config)?))
}
