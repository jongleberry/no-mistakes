pub fn use_diamond_and_cycle() -> i32 {
    let a = {
        use crate::d00::*;
        prod_used()
    };
    let b = {
        use crate::cyc_a::*;
        cyc_prod()
    };
    a + b
}
