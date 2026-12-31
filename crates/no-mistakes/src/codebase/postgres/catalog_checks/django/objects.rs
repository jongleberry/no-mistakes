use super::{
    ast::{call, kw, list, string},
    field::q,
    model::Table,
};
use anyhow::{ensure, Context, Result};
use ruff_python_ast::Expr;

impl Table {
    pub fn object(&self, v: &Expr) -> Result<String> {
        let (kind, c) = call(v, "models")?;
        if kind == "CheckConstraint" {
            return self.check(c);
        }
        self.index_or_unique(c, kind)
    }
    fn check(&self, c: &ruff_python_ast::ExprCall) -> Result<String> {
        let name = q(string(kw(c, "name").context("unnamed check")?)?);
        let condition = kw(c, "condition")
            .or_else(|| kw(c, "check"))
            .context("missing check")?;
        let ("Q", query) = call(condition, "models")? else {
            anyhow::bail!("computed check")
        };
        ensure!(
            query.arguments.args.is_empty() && !query.arguments.keywords.is_empty(),
            "unsupported check expression"
        );
        let mut terms = Vec::new();
        for term in &query.arguments.keywords {
            let lookup = term.arg.as_ref().context("dynamic check")?.as_str();
            let (field, op) = lookup.split_once("__").unwrap_or((lookup, "exact"));
            let sql = match op {
                "gte" => ">=",
                "gt" => ">",
                "lt" => "<",
                "lte" => "<=",
                "exact" => "=",
                _ => anyhow::bail!("unsupported check comparison {op}"),
            };
            let col = q(&self.fields.get(field).context("unknown check field")?.col);
            let value = match &term.value {
                Expr::NumberLiteral(n) => {
                    let ruff_python_ast::Number::Int(i) = &n.value else {
                        anyhow::bail!("non-integral check")
                    };
                    i.to_string()
                }
                _ => anyhow::bail!("computed check value"),
            };
            terms.push(format!("{col} {sql} {value}"));
        }
        Ok(format!(
            "ALTER TABLE {} ADD CONSTRAINT {name} CHECK ({})",
            q(&self.name),
            terms.join(" AND ")
        ))
    }
    fn index_or_unique(&self, c: &ruff_python_ast::ExprCall, kind: &str) -> Result<String> {
        ensure!(
            c.arguments.keywords.iter().all(|k| k
                .arg
                .as_ref()
                .is_some_and(|n| matches!(n.as_str(), "name" | "fields"))),
            "unsupported {kind} options"
        );
        let name = q(string(
            kw(c, "name").context("unnamed index or constraint")?,
        )?);
        let mut cols = vec![];
        for field in list(kw(c, "fields").context("computed index or constraint")?)? {
            let n = string(field)?;
            let col = &self
                .fields
                .get(n.trim_start_matches('-'))
                .context("missing index field")?
                .col;
            cols.push(format!(
                "{}{}",
                q(col),
                if n.starts_with('-') { " DESC" } else { "" }
            ));
        }
        let cols = cols.join(", ");
        let t = q(&self.name);
        match kind {
            "Index" => Ok(format!("CREATE INDEX {name} ON {t} ({cols})")),
            "UniqueConstraint" => Ok(format!(
                "ALTER TABLE {t} ADD CONSTRAINT {name} UNIQUE ({cols})"
            )),
            _ => anyhow::bail!("unsupported {kind}"),
        }
    }
}
