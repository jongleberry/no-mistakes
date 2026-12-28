use super::{Shape, Value, Values};

// Keep separate maxima until the configured limit is available. A larger
// uncertain arm must neither inflate nor hide a smaller proven violation.
pub(super) fn retry_shape(target: &'static str, counts: Values<'_>) -> Shape {
    let mut proven = 0;
    let mut replaceable = 0;
    let mut uncertain = Some(0_u64);
    let mut unread = false;
    for (value, path) in counts {
        let n = match value {
            Value::Count(n) => n,
            Value::Undefined | Value::Boolean(false) => 0,
            _ => {
                if path.uncertain {
                    uncertain = None;
                } else {
                    unread = true;
                }
                continue;
            }
        };
        if path.uncertain {
            uncertain = uncertain.map(|max| max.max(n));
        } else if path.replaceable {
            replaceable = replaceable.max(n);
        } else {
            proven = proven.max(n);
        }
    }
    if !unread && uncertain == Some(0) && proven == 0 && replaceable > 0 {
        Shape::ReplaceableRetry(target, Some(replaceable))
    } else if uncertain.is_none_or(|n| n > proven) || unread || replaceable > proven {
        Shape::PartialRetry {
            target,
            proven,
            replaceable,
            uncertain,
            unread,
        }
    } else {
        Shape::Retry(target, Some(proven))
    }
}
