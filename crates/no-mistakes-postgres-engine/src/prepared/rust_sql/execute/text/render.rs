use super::{Part, Source, Text};
use crate::embedded::{INTERNAL_BIND, INTERNAL_PLACEHOLDER};
use crate::{EmbeddedSqlIdentifierOrigin, EmbeddedSqlIdentifierOriginKind};

pub(crate) struct Rendered {
    pub(crate) sql: String,
    pub(crate) positions: Vec<(u32, u32)>,
    pub(crate) origins: Vec<EmbeddedSqlIdentifierOrigin>,
    pub(crate) dynamic: bool,
}

/// Render every alternative composition that has at least one literal
/// fragment supplying SQL context; each is checked on its own.
pub(crate) fn render(text: &Text) -> Vec<Rendered> {
    text.alternatives()
        .iter()
        .filter_map(|parts| render_alternative(parts))
        .collect()
}

fn render_alternative(parts: &[Part]) -> Option<Rendered> {
    if !parts.iter().any(|part| matches!(part, Part::Literal(_))) {
        return None;
    }
    let mut sql = String::new();
    let mut origins = Vec::new();
    let (mut placeholder, mut bind, mut dynamic) = (0u32, 0u32, false);
    for part in parts {
        match part {
            Part::Literal(literal) => sql.push_str(literal),
            Part::Hole(source) => {
                dynamic = true;
                placeholder += 1;
                sql.push_str(INTERNAL_PLACEHOLDER);
                sql.push_str(&placeholder.to_string());
                if let Some(origin) = origin(placeholder, source) {
                    origins.push(origin);
                }
            }
            Part::Bind(_) => {
                dynamic = true;
                bind += 1;
                sql.push_str(INTERNAL_BIND);
                sql.push_str(&bind.to_string());
            }
        }
    }
    let (sql, positions) = crate::embedded::publish_placeholders_with_positions(sql);
    Some(Rendered {
        sql,
        positions,
        origins,
        dynamic,
    })
}

fn origin(placeholder: u32, source: &Source) -> Option<EmbeddedSqlIdentifierOrigin> {
    match source {
        Source::Unknown => None,
        Source::Parameter {
            name,
            bounded: false,
            ..
        } => Some(EmbeddedSqlIdentifierOrigin {
            placeholder,
            target: name.clone(),
            kind: EmbeddedSqlIdentifierOriginKind::Parameter,
        }),
        Source::Parameter { bounded: true, .. } => None,
        Source::Environment { key } => Some(EmbeddedSqlIdentifierOrigin {
            placeholder,
            target: key.as_ref().map_or_else(
                || "std::env::var(<dynamic>)".to_string(),
                |key| format!("std::env::var({key:?})"),
            ),
            kind: EmbeddedSqlIdentifierOriginKind::Environment,
        }),
    }
}
