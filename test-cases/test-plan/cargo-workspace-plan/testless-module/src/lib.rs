mod clock;
// Only unit tests build it, and it holds no test.
#[cfg(test)]
mod clock_fixed;
pub mod report;

impl report::Report {
    pub fn age(&self) -> u64 {
        clock::now() - self.start
    }
}
