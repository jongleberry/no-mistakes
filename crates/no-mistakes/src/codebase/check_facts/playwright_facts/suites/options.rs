use super::{SuiteOptions, Value};

pub(super) fn linked(
    argument: &SuiteOptions,
    lookup: &impl Fn(&str) -> Option<Value>,
) -> SuiteOptions {
    match argument {
        SuiteOptions::Awaited(value) => match linked(value, lookup) {
            SuiteOptions::Promise(result) => *result,
            other => other,
        },
        SuiteOptions::Imported(name) => match lookup(name) {
            Some(Value::Other | Value::Function(_)) => SuiteOptions::Inherit,
            Some(Value::Object(options)) => options,
            Some(Value::Override) => SuiteOptions::Replace,
            _ => SuiteOptions::Unknown,
        },
        SuiteOptions::Factory(name) => match lookup(name) {
            Some(Value::Function(options)) => options,
            _ => SuiteOptions::Unknown,
        },
        SuiteOptions::Fallback(left, right, or) => match linked(left, lookup) {
            SuiteOptions::Nullish => linked(right, lookup),
            SuiteOptions::False if *or => linked(right, lookup),
            value => value,
        },
        SuiteOptions::Combined { parts, conditional } => {
            let mut result = SuiteOptions::Inherit;
            for part in parts {
                match linked(part, lookup) {
                    unreadable @ SuiteOptions::Unreadable(_) => return unreadable,
                    SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False => {}
                    SuiteOptions::Unknown if result == SuiteOptions::Inherit => {
                        result = SuiteOptions::Unknown;
                    }
                    SuiteOptions::Unknown if result == SuiteOptions::Unknown => {}
                    _ if *conditional => return SuiteOptions::Ambiguous,
                    SuiteOptions::Replace => return SuiteOptions::Replace,
                    SuiteOptions::InitialBase(base) | SuiteOptions::Base(base)
                        if result == SuiteOptions::Inherit =>
                    {
                        result = SuiteOptions::Base(base);
                    }
                    _ => result = SuiteOptions::Ambiguous,
                }
            }
            result
        }
        options => options.clone(),
    }
}
