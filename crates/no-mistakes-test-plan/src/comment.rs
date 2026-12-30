use anyhow::{Context, Result};
use no_mistakes_core::tests::CommentArgs;
use no_mistakes_core::tests::TestPlan;
use std::fs;
use std::process::ExitCode;

pub use no_mistakes_core::tests::comment_render::render_markdown_plan;

pub fn run(args: CommentArgs) -> Result<ExitCode> {
    let content = fs::read_to_string(&args.plan)
        .with_context(|| format!("Failed to read plan from {}", args.plan.display()))?;
    let plan = TestPlan::from_saved_json(&content)
        .context("Failed to parse plan JSON. Make sure it is a valid output of `tests plan`.")?;

    let markdown = render_markdown_plan(&plan);
    no_mistakes_core::invocation::commit_timeout()?;

    if let Some(ref out_path) = args.out {
        fs::write(out_path, &markdown).with_context(|| {
            format!("Failed to write markdown comment to {}", out_path.display())
        })?;
    } else {
        println!("{}", markdown);
    }

    Ok(ExitCode::SUCCESS)
}

const _: fn(CommentArgs) -> Result<ExitCode> = run;
