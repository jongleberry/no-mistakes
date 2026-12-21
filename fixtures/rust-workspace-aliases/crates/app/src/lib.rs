pub mod consumer;
pub mod counterexamples;

pub fn run() -> &'static str {
    consumer::execute()
}
