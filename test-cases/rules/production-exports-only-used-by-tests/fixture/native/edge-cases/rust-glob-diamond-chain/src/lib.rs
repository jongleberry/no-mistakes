pub mod leaf {
    pub fn prod_used() -> i32 { 1 }
    pub fn test_only() -> i32 { 2 }
}

pub mod cyc_a {
    pub use crate::cyc_b::*;
}
pub mod cyc_b {
    pub use crate::cyc_a::*;
    pub fn cyc_prod() -> i32 { 3 }
    pub fn cyc_test_only() -> i32 { 4 }
}

// 24-level chain of glob re-export diamonds (2^24 = 16,777,216 distinct paths)
pub mod d24 { pub use crate::leaf::*; }
pub mod d23a { pub use crate::d24::*; }
pub mod d23b { pub use crate::d24::*; }
pub mod d23 { pub use crate::d23a::*; pub use crate::d23b::*; }
pub mod d22a { pub use crate::d23::*; }
pub mod d22b { pub use crate::d23::*; }
pub mod d22 { pub use crate::d22a::*; pub use crate::d22b::*; }
pub mod d21a { pub use crate::d22::*; }
pub mod d21b { pub use crate::d22::*; }
pub mod d21 { pub use crate::d21a::*; pub use crate::d21b::*; }
pub mod d20a { pub use crate::d21::*; }
pub mod d20b { pub use crate::d21::*; }
pub mod d20 { pub use crate::d20a::*; pub use crate::d20b::*; }
pub mod d19a { pub use crate::d20::*; }
pub mod d19b { pub use crate::d20::*; }
pub mod d19 { pub use crate::d19a::*; pub use crate::d19b::*; }
pub mod d18a { pub use crate::d19::*; }
pub mod d18b { pub use crate::d19::*; }
pub mod d18 { pub use crate::d18a::*; pub use crate::d18b::*; }
pub mod d17a { pub use crate::d18::*; }
pub mod d17b { pub use crate::d18::*; }
pub mod d17 { pub use crate::d17a::*; pub use crate::d17b::*; }
pub mod d16a { pub use crate::d17::*; }
pub mod d16b { pub use crate::d17::*; }
pub mod d16 { pub use crate::d16a::*; pub use crate::d16b::*; }
pub mod d15a { pub use crate::d16::*; }
pub mod d15b { pub use crate::d16::*; }
pub mod d15 { pub use crate::d15a::*; pub use crate::d15b::*; }
pub mod d14a { pub use crate::d15::*; }
pub mod d14b { pub use crate::d15::*; }
pub mod d14 { pub use crate::d14a::*; pub use crate::d14b::*; }
pub mod d13a { pub use crate::d14::*; }
pub mod d13b { pub use crate::d14::*; }
pub mod d13 { pub use crate::d13a::*; pub use crate::d13b::*; }
pub mod d12a { pub use crate::d13::*; }
pub mod d12b { pub use crate::d13::*; }
pub mod d12 { pub use crate::d12a::*; pub use crate::d12b::*; }
pub mod d11a { pub use crate::d12::*; }
pub mod d11b { pub use crate::d12::*; }
pub mod d11 { pub use crate::d11a::*; pub use crate::d11b::*; }
pub mod d10a { pub use crate::d11::*; }
pub mod d10b { pub use crate::d11::*; }
pub mod d10 { pub use crate::d10a::*; pub use crate::d10b::*; }
pub mod d09a { pub use crate::d10::*; }
pub mod d09b { pub use crate::d10::*; }
pub mod d09 { pub use crate::d09a::*; pub use crate::d09b::*; }
pub mod d08a { pub use crate::d09::*; }
pub mod d08b { pub use crate::d09::*; }
pub mod d08 { pub use crate::d08a::*; pub use crate::d08b::*; }
pub mod d07a { pub use crate::d08::*; }
pub mod d07b { pub use crate::d08::*; }
pub mod d07 { pub use crate::d07a::*; pub use crate::d07b::*; }
pub mod d06a { pub use crate::d07::*; }
pub mod d06b { pub use crate::d07::*; }
pub mod d06 { pub use crate::d06a::*; pub use crate::d06b::*; }
pub mod d05a { pub use crate::d06::*; }
pub mod d05b { pub use crate::d06::*; }
pub mod d05 { pub use crate::d05a::*; pub use crate::d05b::*; }
pub mod d04a { pub use crate::d05::*; }
pub mod d04b { pub use crate::d05::*; }
pub mod d04 { pub use crate::d04a::*; pub use crate::d04b::*; }
pub mod d03a { pub use crate::d04::*; }
pub mod d03b { pub use crate::d04::*; }
pub mod d03 { pub use crate::d03a::*; pub use crate::d03b::*; }
pub mod d02a { pub use crate::d03::*; }
pub mod d02b { pub use crate::d03::*; }
pub mod d02 { pub use crate::d02a::*; pub use crate::d02b::*; }
pub mod d01a { pub use crate::d02::*; }
pub mod d01b { pub use crate::d02::*; }
pub mod d00 { pub use crate::d01a::*; pub use crate::d01b::*; }

pub mod consumer;
pub fn prod_entry() -> i32 { consumer::use_diamond_and_cycle() }
