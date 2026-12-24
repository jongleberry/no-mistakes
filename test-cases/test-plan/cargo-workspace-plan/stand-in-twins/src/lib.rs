// The same as a `cfg_attr` path, written as two declarations.
#[cfg(not(test))]
mod clock;
#[cfg(test)]
#[path = "clock_fixed.rs"]
mod clock;
pub mod report;

impl report::Report {
    pub fn age(&self) -> u64 {
        clock::now() - self.start
    }
}
