use super::{
    ast::{arg, list, string},
    field::{generated, q},
    model::{id, Models},
};
use anyhow::{ensure, Context, Result};
use ruff_python_ast::{Expr, ExprCall};
use std::collections::BTreeMap;

impl Models {
    pub fn alter_together(&mut self, app: &str, c: &ExprCall) -> Result<String> {
        let name = string(arg(c, "name", 0)?)?;
        let table = self
            .tables
            .get_mut(&id(app, name))
            .context("unknown model")?;
        let groups = arg(c, "unique_together", 1)?;
        let entries: &[Expr] = match groups {
            Expr::Set(s) => &s.elts,
            Expr::Call(c)
                if matches!(c.func.as_ref(),Expr::Name(n) if n.id.as_str()=="set")
                    && c.arguments.is_empty() =>
            {
                &[]
            }
            _ => list(groups)?,
        };
        let mut next = BTreeMap::new();
        for entry in entries {
            let cols = list(entry)?
                .iter()
                .map(|e| {
                    Ok(table
                        .fields
                        .get(string(e)?)
                        .context("missing unique_together field")?
                        .col
                        .clone())
                })
                .collect::<Result<Vec<_>>>()?;
            ensure!(!cols.is_empty(), "empty unique_together group");
            let constraint = generated(
                &table.name,
                &cols.iter().map(String::as_str).collect::<Vec<_>>(),
                "_uniq",
            )?;
            next.insert(cols, constraint);
        }
        let t = q(&table.name);
        let mut ddl = Vec::new();
        for (cols, name) in &table.together {
            if !next.contains_key(cols) {
                ddl.push(format!("ALTER TABLE {t} DROP CONSTRAINT {}", q(name)));
            }
        }
        for (cols, name) in &next {
            if !table.together.contains_key(cols) {
                let columns = cols.iter().map(|c| q(c)).collect::<Vec<_>>().join(", ");
                ddl.push(format!(
                    "ALTER TABLE {t} ADD CONSTRAINT {} UNIQUE ({columns})",
                    q(name)
                ));
            }
        }
        table.together = next;
        Ok(ddl.join("; "))
    }
}

// A reverse noop says nothing about the forward callback.
pub(super) fn forward_noop(c: &ExprCall) -> bool {
    matches!(c.arguments.find_argument_value("code",0),Some(Expr::Attribute(a)) if a.attr.as_str()=="noop" && matches!(a.value.as_ref(),Expr::Attribute(b) if b.attr.as_str()=="RunPython" && matches!(b.value.as_ref(),Expr::Name(n) if n.id.as_str()=="migrations")))
}
