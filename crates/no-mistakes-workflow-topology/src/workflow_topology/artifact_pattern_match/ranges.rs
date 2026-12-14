pub(super) fn numeric_range(body: &[char], max: usize) -> Option<Vec<String>> {
    let text: String = body.iter().collect();
    let segments: Vec<&str> = text.split("..").collect();
    if segments.len() < 2 || segments.len() > 3 {
        return None;
    }
    let start = segments[0].parse::<i64>().ok()?;
    let end = segments[1].parse::<i64>().ok()?;
    let step = match segments.get(2) {
        Some(raw) => raw.parse::<i64>().ok()?.unsigned_abs().max(1) as i64,
        None => 1,
    };
    Some(stepped_range(start, end, step, max))
}

/// `{a..z}` single-letter alpha ranges, capped at `max` items.
pub(super) fn alpha_range(body: &[char], max: usize) -> Option<Vec<String>> {
    let text: String = body.iter().collect();
    let segments: Vec<&str> = text.split("..").collect();
    if segments.len() < 2 || segments.len() > 3 {
        return None;
    }
    let start = single_alpha(segments[0])?;
    let end = single_alpha(segments[1])?;
    let step = match segments.get(2) {
        Some(raw) => raw.parse::<i64>().ok()?.unsigned_abs().max(1) as u32,
        None => 1,
    };
    let (start, end) = (start as u32, end as u32);
    let mut values = Vec::new();
    if end >= start {
        let mut current = start;
        while current <= end && values.len() < max {
            values.push(char_string(current));
            current += step;
        }
    } else {
        let mut current = start;
        while values.len() < max {
            values.push(char_string(current));
            if current < step || current - step < end {
                break;
            }
            current -= step;
        }
    }
    Some(values)
}

fn single_alpha(segment: &str) -> Option<char> {
    let mut chars = segment.chars();
    let first = chars.next()?;
    (chars.next().is_none() && first.is_ascii_alphabetic()).then_some(first)
}

fn char_string(code_point: u32) -> String {
    char::from_u32(code_point)
        .map(String::from)
        .unwrap_or_default()
}

fn stepped_range(start: i64, end: i64, step: i64, max: usize) -> Vec<String> {
    let mut values = Vec::new();
    if end >= start {
        let mut current = start;
        while current <= end && values.len() < max {
            values.push(current.to_string());
            current += step;
        }
    } else {
        let mut current = start;
        while current >= end && values.len() < max {
            values.push(current.to_string());
            current -= step;
        }
    }
    values
}
