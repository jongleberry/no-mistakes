use crate::sub as s;
use crate::sub::*;

pub fn use_all() -> String {
    let _ = s::ProdStruct::run();
    let _ = crate::sub::ProdEnum::A;
    let _: ProdType = PROD_STATIC;
    format!("{:?}", crate::sub::MACRO_CONST)
}

pub struct ImplHolder;
impl ProdTrait for ImplHolder {}

#[cfg(test)]
mod tests {
    #[test]
    fn calls_super() {
        let _ = crate::sub::super_test_only();
    }
}
