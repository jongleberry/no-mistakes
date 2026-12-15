use super::RULE_ID;
use anyhow::{bail, Result};
pub fn compile_updated_at_columns(raw: &[String]) -> Result<Vec<String>> {
    if raw.is_empty() {
        return Ok(vec!["updated_at".to_string()]);
    }
    let mut columns = Vec::new();
    for value in raw {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            bail!("{RULE_ID} option shapeOptions.updatedAtSweep.columns: empty string");
        }
        let col = no_mistakes_postgres_sql::decoded_parts(trimmed)
            .pop()
            .unwrap_or_else(|| trimmed.to_ascii_lowercase());
        if !columns.contains(&col) {
            columns.push(col);
        }
    }
    Ok(columns)
}
