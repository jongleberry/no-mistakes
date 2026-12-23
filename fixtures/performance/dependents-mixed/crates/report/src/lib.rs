use shapes::area::area_01;
use shapes::shape::Shape;

pub fn describe(shape: &Shape) -> String {
    format!("{}", area_01(shape))
}
