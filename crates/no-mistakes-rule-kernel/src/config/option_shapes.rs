//! Config options that accept more than one YAML shape.
//!
//! A serde `untagged` enum reports "did not match any variant" at the option and
//! drops the error of the field that is wrong. Reading the shape first keeps that
//! error at its own path, and names the accepted shapes when none fits.

/// Implements `Deserialize` for an enum with one variant per YAML shape.
///
/// Shapes: `string`, `boolean`, `number`, `null`, `list` and `mapping`.
#[macro_export]
macro_rules! option_shapes {
    ($type:ident, $accepts:literal, $($shape:ident => $variant:ident),+ $(,)?) => {
        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Shapes;
                impl<'de> serde::de::Visitor<'de> for Shapes {
                    type Value = $type;

                    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        formatter.write_str($accepts)
                    }

                    $($crate::option_shapes!(@ $shape $type $variant);)+
                }
                deserializer.deserialize_any(Shapes)
            }
        }
    };
    (@ string $type:ident $variant:ident) => {
        fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<$type, E> {
            $crate::option_shapes!(@ scalar $type $variant value)
        }
    };
    (@ boolean $type:ident $variant:ident) => {
        fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<$type, E> {
            Ok($type::$variant(value))
        }
    };
    (@ null $type:ident $variant:ident) => {
        fn visit_unit<E: serde::de::Error>(self) -> Result<$type, E> {
            Ok($type::$variant(()))
        }
    };
    (@ number $type:ident $variant:ident) => {
        fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<$type, E> {
            $crate::option_shapes!(@ scalar $type $variant value)
        }

        fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<$type, E> {
            $crate::option_shapes!(@ scalar $type $variant value)
        }

        fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<$type, E> {
            $crate::option_shapes!(@ scalar $type $variant value)
        }
    };
    (@ list $type:ident $variant:ident) => {
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, items: A) -> Result<$type, A::Error> {
            let items = serde::de::value::SeqAccessDeserializer::new(items);
            serde::Deserialize::deserialize(items).map($type::$variant)
        }
    };
    (@ mapping $type:ident $variant:ident) => {
        fn visit_map<A: serde::de::MapAccess<'de>>(self, fields: A) -> Result<$type, A::Error> {
            let fields = serde::de::value::MapAccessDeserializer::new(fields);
            serde::Deserialize::deserialize(fields).map($type::$variant)
        }
    };
    (@ scalar $type:ident $variant:ident $value:ident) => {
        serde::Deserialize::deserialize(serde::de::IntoDeserializer::<E>::into_deserializer($value))
            .map($type::$variant)
    };
}

/// Reads a key that is written down. An `Option` alone reads a null value as an
/// absent key, which hides a selector without a value.
pub fn present<'de, T, D>(value: D) -> Result<Option<T>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    T::deserialize(value).map(Some)
}

/// Reads a list that is written down. A `Vec` alone reads a null value as an empty
/// list, which hides a key without a value.
pub fn present_list<'de, T, D>(value: D) -> Result<Vec<T>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    use serde::de::{Deserialize, Error, Unexpected};
    Option::deserialize(value)?.ok_or_else(|| D::Error::invalid_type(Unexpected::Unit, &"a list"))
}

/// Returns the one selector that a mapping sets, or says which ones it can set.
pub fn exactly_one<T>(
    selectors: impl IntoIterator<Item = Option<T>>,
    accepts: &str,
) -> Result<T, String> {
    let mut set = selectors.into_iter().flatten();
    match (set.next(), set.count()) {
        (Some(selector), 0) => Ok(selector),
        (None, _) => Err(format!("one key is missing; {accepts}")),
        (Some(_), more) => Err(format!("{} selectors are set; {accepts}", more + 1)),
    }
}

/// Replaces the Rust type that serde names as the expected value by its YAML shape.
pub fn plain_expectation(error: &str) -> String {
    let Some((found, expected)) = error.rsplit_once(", expected ") else {
        return error.to_string();
    };
    let found = match found.strip_suffix("invalid type: unit value") {
        Some(location) => format!("{location}invalid type: null"),
        None => found.to_string(),
    };
    let expected = match expected {
        "u8" | "u16" | "u32" | "u64" | "usize" => "a whole number, 0 or more",
        "i8" | "i16" | "i32" | "i64" | "isize" => "a whole number",
        "f32" | "f64" => "a number",
        "a Value::Tagged enum" => "a string",
        name if name.starts_with("struct ") => "a mapping",
        other => other,
    };
    format!("{found}, expected {expected}")
}

#[cfg(test)]
mod tests;
