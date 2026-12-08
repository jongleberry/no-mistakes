use super::TYPE_ALIASES;
use crate::idents::ident_key;

pub(super) fn format_pg_catalog_builtin(
    ident: &sqlparser::ast::Ident,
    mods: &[String],
) -> Option<String> {
    let physical = crate::migration::pg_catalog_type_alias(&ident_key(ident))?;
    let base = physical.strip_prefix("pg_catalog.")?;
    let (scalar, suffix) = base
        .strip_suffix("[]")
        .map_or((base, ""), |inner| (inner, "[]"));
    let joined = mods.join(",");
    let formatted = match scalar {
        "bpchar" if mods.is_empty() => "bpchar".to_string(),
        "bpchar" => format!("character({joined})"),
        "char" => r#""char""#.to_string(),
        "bit" if mods.is_empty() => r#""bit""#.to_string(),
        "bit" => format!("bit({joined})"),
        "varbit" if mods.is_empty() => "bit varying".to_string(),
        "varbit" => format!("bit varying({joined})"),
        "numeric" => match mods {
            [] => "numeric".to_string(),
            [p] => format!("numeric({p},0)"),
            _ => format!("numeric({joined})"),
        },
        "timestamp" => format_pg_temporal("timestamp", "without time zone", &joined),
        "timestamptz" => format_pg_temporal("timestamp", "with time zone", &joined),
        "time" => format_pg_temporal("time", "without time zone", &joined),
        "timetz" => format_pg_temporal("time", "with time zone", &joined),
        other => {
            let display = TYPE_ALIASES
                .iter()
                .find_map(|(key, alias)| (*key == other).then_some(*alias))
                .unwrap_or(other);
            if joined.is_empty() {
                display.to_string()
            } else {
                format!("{display}({joined})")
            }
        }
    };
    Some(format!("{formatted}{suffix}"))
}

fn format_pg_temporal(base: &str, tz: &str, mods: &str) -> String {
    if mods.is_empty() {
        format!("{base} {tz}")
    } else {
        format!("{base}({mods}) {tz}")
    }
}
