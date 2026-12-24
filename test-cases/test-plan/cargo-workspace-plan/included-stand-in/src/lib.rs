// Unit tests take the file that `fixed.rs` declares.
#[cfg(not(test))]
mod clock;
pub mod report;

include!("fixed.rs");

impl report::Report {
    pub fn age(&self) -> u64 {
        clock::now() - self.start
    }
}
