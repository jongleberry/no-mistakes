// Unit tests take the second file, and an integration test mounts it too.
#[cfg_attr(test, path = "clock_fixed.rs")]
mod clock;
pub mod report;

pub const STEP: u64 = 1;

impl report::Report {
    pub fn age(&self) -> u64 {
        clock::now() - self.start
    }
}
