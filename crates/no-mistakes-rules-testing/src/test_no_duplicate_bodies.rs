pub mod baseline;
mod extract;
pub mod groups;
pub mod native;
mod registrations;

pub use extract::{collect, TestBody};
pub use groups::RULE_ID;
pub use no_mistakes_testing_engine::test_no_duplicate_bodies::{Options, ReportedTest, TestSpan};
