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
            Some(Value::Object(object)) => object.options,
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
            combine(parts.iter().map(|part| linked(part, lookup)), *conditional)
        }
        options => options.clone(),
    }
}

fn combine(parts: impl Iterator<Item = SuiteOptions>, conditional: bool) -> SuiteOptions {
    if conditional {
        return conditional_combine(parts);
    }
    let mut result = SuiteOptions::Inherit;
    let mut uncertain = false;
    let mut replace = false;
    let mut candidates = Vec::new();
    for part in parts {
        match part {
            SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False => {}
            SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) => {
                if !candidates.contains(&base) {
                    candidates.push(base.clone());
                }
                result = SuiteOptions::Base(base);
            }
            SuiteOptions::Unreadable(nested) => {
                uncertain = true;
                for base in nested {
                    if !candidates.contains(&base) {
                        candidates.push(base);
                    }
                }
            }
            SuiteOptions::Unknown | SuiteOptions::UnknownBase | SuiteOptions::Ambiguous => {
                uncertain = true;
            }
            SuiteOptions::Replace => replace = true,
            _ => uncertain = true,
        }
    }
    if replace {
        SuiteOptions::Replace
    } else if uncertain {
        SuiteOptions::Unreadable(candidates)
    } else {
        result
    }
}

fn conditional_combine(parts: impl Iterator<Item = SuiteOptions>) -> SuiteOptions {
    let mut result = SuiteOptions::Inherit;
    let mut inherits = false;
    let mut candidates = Vec::new();
    for part in parts {
        match part {
            SuiteOptions::InitialBase(base) | SuiteOptions::Base(base) => candidates.push(base),
            SuiteOptions::Unreadable(nested) => {
                inherits |= nested.is_empty();
                candidates.extend(nested);
                result = SuiteOptions::Unreadable(Vec::new());
            }
            SuiteOptions::Inherit | SuiteOptions::Nullish | SuiteOptions::False => inherits = true,
            SuiteOptions::Unknown | SuiteOptions::UnknownBase => {
                // A helper or dynamic value can leave the inherited base in effect.
                inherits = true;
                result = if result == SuiteOptions::Inherit || result == part {
                    part
                } else {
                    SuiteOptions::Ambiguous
                };
            }
            _ => result = SuiteOptions::Ambiguous,
        }
    }
    if candidates.is_empty() {
        return result;
    }
    candidates.sort_unstable();
    candidates.dedup();
    if inherits {
        SuiteOptions::OptionalBases(candidates)
    } else {
        SuiteOptions::Unreadable(candidates)
    }
}
