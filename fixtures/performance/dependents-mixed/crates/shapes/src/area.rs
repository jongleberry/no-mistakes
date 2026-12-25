use crate::shape::Shape;

pub fn area_01(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 1.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_02(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 2.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_03(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 3.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_04(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 4.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_05(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 5.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_06(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 6.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_07(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 7.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_08(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 8.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_09(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 9.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_10(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 10.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_11(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 11.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_12(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 12.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_13(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 13.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_14(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 14.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_15(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 15.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}

pub fn area_16(shape: &Shape) -> f64 {
    let scaled = crate::scale::scale(shape, 16.0);
    let other = crate::scale::scale(&scaled, 2.0);
    f64::max(scaled.width * scaled.height, other.width * other.height)
}
