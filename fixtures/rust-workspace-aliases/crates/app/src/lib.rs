pub mod consumer;
pub mod counterexamples;

pub fn run() -> &'static str {
    consumer::execute()
}

#[path = "../scripts/shared.rs"]
mod shared;
