#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrderingKey {
    Static(String),
    Template { parts: Vec<String>, text: String },
}

impl OrderingKey {
    pub fn provably_disjoint(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Static(left), Self::Static(right)) => left != right,
            (Self::Static(value), Self::Template { parts, .. })
            | (Self::Template { parts, .. }, Self::Static(value)) => !matches_static(parts, value),
            (Self::Template { parts: left, .. }, Self::Template { parts: right, .. }) => {
                templates_disjoint(left, right)
            }
        }
    }

    pub fn message_text(&self) -> String {
        match self {
            Self::Static(value) => format!("{value:?}"),
            Self::Template { text, .. } => text.clone(),
        }
    }
}

fn matches_static(parts: &[String], text: &str) -> bool {
    let Some((first, rest)) = parts.split_first() else {
        return false;
    };
    if !text.starts_with(first) {
        return false;
    }
    let mut at = first.len();
    let (middle, last) = rest.split_at(rest.len().saturating_sub(1));
    for part in middle {
        if part.is_empty() {
            continue;
        }
        let Some(found) = text[at..].find(part) else {
            return false;
        };
        at += found + part.len();
    }
    let Some(last) = last.first() else {
        return text == first;
    };
    text.len() >= at + last.len() && text[at..].ends_with(last)
}

fn templates_disjoint(left: &[String], right: &[String]) -> bool {
    fixed_parts_disjoint(left.first(), right.first(), |a, b| a.starts_with(b))
        || fixed_parts_disjoint(left.last(), right.last(), |a, b| a.ends_with(b))
}

fn fixed_parts_disjoint(
    left: Option<&String>,
    right: Option<&String>,
    contains: fn(&str, &str) -> bool,
) -> bool {
    let (Some(left), Some(right)) = (left, right) else {
        return false;
    };
    !left.is_empty() && !right.is_empty() && !contains(left, right) && !contains(right, left)
}
