macro_rules! cfg { ($($t:tt)*) => { include_str!("../data") }; }
const VALUE: &str = cfg!(feature = "png");

#[test]
fn unit() {}
