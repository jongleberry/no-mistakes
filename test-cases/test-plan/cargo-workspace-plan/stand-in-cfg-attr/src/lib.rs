// Unit tests take the second file. Neither file holds a test.
#[cfg_attr(test, path = "clock_fixed.rs")]
mod clock;
pub mod report;

impl report::Report {
    pub fn age(&self) -> u64 {
        clock::now() - self.start
    }
}
