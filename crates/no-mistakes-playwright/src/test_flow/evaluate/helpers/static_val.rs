use super::{HelperValue, Record};
use crate::test_flow::StaticValue;
use std::{cell::Cell, rc::Rc};

pub(in crate::test_flow::evaluate) fn static_to_value<T: HelperValue>(val: &StaticValue) -> T {
    match val {
        StaticValue::Text(text) => T::text(text.clone()),
        StaticValue::Number(number) => T::number(*number),
        StaticValue::Boolean(boolean) => T::boolean(*boolean),
        StaticValue::Object(fields) => T::record(Rc::new(Record {
            fields: fields
                .iter()
                .map(|(k, v)| (k.clone(), static_to_value(v)))
                .collect(),
            written: T::unknown(),
            escaped: Cell::new(false),
        })),
        StaticValue::Array(items) => {
            T::sequence(items.iter().map(static_to_value).collect::<Vec<_>>().into())
        }
    }
}
