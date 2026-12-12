use sqlparser::ast::TypeModifier;

// PostgreSQL stores these field masks in interval typmods.
// See datetime.h and intervaltypmodout in the PostgreSQL sources.
const YEAR: i32 = 1 << 2;
const MONTH: i32 = 1 << 1;
const DAY: i32 = 1 << 3;
const HOUR: i32 = 1 << 10;
const MINUTE: i32 = 1 << 11;
const SECOND: i32 = 1 << 12;
const FULL_RANGE: i32 = 0x7fff;
const MAX_PRECISION: i32 = 6;

const FIELDS: &[(i32, &str)] = &[
    (FULL_RANGE, ""),
    (YEAR, " year"),
    (MONTH, " month"),
    (DAY, " day"),
    (HOUR, " hour"),
    (MINUTE, " minute"),
    (SECOND, " second"),
    (YEAR | MONTH, " year to month"),
    (DAY | HOUR, " day to hour"),
    (DAY | HOUR | MINUTE, " day to minute"),
    (DAY | HOUR | MINUTE | SECOND, " day to second"),
    (HOUR | MINUTE, " hour to minute"),
    (HOUR | MINUTE | SECOND, " hour to second"),
    (MINUTE | SECOND, " minute to second"),
];

pub(super) fn display(modifiers: &[TypeModifier]) -> Option<String> {
    let [fields, precision @ ..] = modifiers else {
        return Some("interval".into());
    };
    let fields = integer(fields)?;
    let label = FIELDS
        .iter()
        .find_map(|&(mask, label)| (mask == fields).then_some(label))?;
    match precision {
        [] => Some(format!("interval{label}")),
        [precision] => {
            let precision = integer(precision)?;
            (precision >= 0).then(|| format!("interval{label}({})", precision.min(MAX_PRECISION)))
        }
        _ => None,
    }
}

fn integer(modifier: &TypeModifier) -> Option<i32> {
    match modifier {
        TypeModifier::Number(value, false) | TypeModifier::String(value) => {
            value.trim().parse().ok()
        }
        _ => None,
    }
}
