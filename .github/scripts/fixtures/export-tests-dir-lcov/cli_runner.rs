#[path = "crates/no-mistakes/src/tests/plan.rs"]
mod plan;

fn main() {
    let _ = plan::cli_only_line();
}
