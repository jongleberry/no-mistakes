#[path = "crates/no-mistakes/src/tests/plan.rs"]
mod plan;
#[path = "crates/no-mistakes/src/other/util.rs"]
mod util;

fn main() {
    let _ = plan::selected_line() + plan::impacted_checks_args::plan_arg() + util::unrelated();
}
