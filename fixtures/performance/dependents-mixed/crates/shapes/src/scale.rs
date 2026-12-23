use crate::shape::Shape;

pub fn scale(shape: &Shape, by: f64) -> Shape {
    Shape { width: shape.width * by, height: shape.height * by }
}
