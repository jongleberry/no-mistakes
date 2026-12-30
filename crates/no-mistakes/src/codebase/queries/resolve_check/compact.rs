use super::super::render::to_compact_json;
use super::{batch_report, compute, compute_many, ResolveCheckArgs};
use anyhow::Result;

pub fn run_compact_json(args: ResolveCheckArgs) -> Result<String> {
    if args.files.len() == 1 {
        to_compact_json(&compute(&args)?)
    } else {
        to_compact_json(&batch_report(compute_many(&args)?))
    }
}

pub fn run_compact_json_batch(args: ResolveCheckArgs) -> Result<String> {
    to_compact_json(&batch_report(compute_many(&args)?))
}
