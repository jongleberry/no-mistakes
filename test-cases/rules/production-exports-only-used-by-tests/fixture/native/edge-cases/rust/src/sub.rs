pub struct ProdStruct;
pub enum ProdEnum { A }
pub trait ProdTrait {}
pub type ProdType = i32;
pub const MACRO_CONST: i32 = 1;
pub static PROD_STATIC: i32 = 2;

pub struct RenamedExport;
pub(super) fn super_test_only() -> i32 { 3 }
pub(in crate::sub) fn scoped_helper() -> i32 { 4 }
pub fn fn_local_test_only() -> i32 { 5 }
pub fn fn_local_mod_test_only() -> i32 { 6 }
pub fn fn_local_prod_used() -> i32 { 7 }

impl ProdStruct {
    pub fn run() -> i32 {
        let _ = super::consumer::use_all();
        self::MACRO_CONST
    }
}

#[cfg(all(test, not(feature = "none")))]
fn cfg_all_test() -> i32 {
    scoped_helper()
}

#[cfg(test)]
impl ProdStruct {
    fn test_only_impl() -> i32 { scoped_helper() }
}
