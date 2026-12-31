use super::field::{q, Field};
use anyhow::{ensure, Context, Result};
impl Field {
    pub(super) fn alter(&self, next: &Self, name: &str) -> Result<String> {
        ensure!(
            self.pk == next.pk
                && self.positive == next.positive
                && self.col == next.col
                && self.target == next.target
                && self.auto == next.auto,
            "unresolved key or column change"
        );
        let t = q(name);
        let col = q(&self.col);
        let mut ddl = vec![];
        if self.ty != next.ty {
            ensure!(!self.pk && self.target.is_none(), "referenced type change");
            ddl.push(format!(
                "ALTER TABLE {t} ALTER COLUMN {col} TYPE {} USING {col}::{}",
                next.ty, next.ty
            ));
        }
        if self.null != next.null {
            let action = if next.null { "DROP" } else { "SET" };
            ddl.push(format!(
                "ALTER TABLE {t} ALTER COLUMN {col} {action} NOT NULL"
            ));
        }
        self.change_index(next, name, &mut ddl)?;
        Ok(ddl.join("; "))
    }
    fn change_index(&self, next: &Self, name: &str, ddl: &mut Vec<String>) -> Result<()> {
        let t = q(name);
        let col = q(&self.col);
        if self.index != next.index || self.unique != next.unique {
            ensure!(
                self.target.is_none()
                    && !self.unique
                    && !self.ty.starts_with("varchar")
                    && self.ty != "text",
                "unresolved implicit constraint change"
            );
            if self.index {
                ddl.push(format!(
                    "DROP INDEX {}",
                    q(self.index_name.as_deref().context("index still pending")?)
                ));
            }
            if next.unique {
                ddl.push(format!("ALTER TABLE {t} ADD UNIQUE ({col})"));
            }
            next.extras(name, ddl)?;
        }
        Ok(())
    }
}
