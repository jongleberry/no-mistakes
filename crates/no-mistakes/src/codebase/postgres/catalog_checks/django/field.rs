use super::{
    ast::{arg, call, flag, kw, string},
    model::{Models, Table},
};
use crate::config::v2::schema::ImplicitPrimaryKey;
use anyhow::{bail, ensure, Context, Result};
use md5::{Digest, Md5};
use ruff_python_ast::Expr;

// Only DDL lowered from Django can introduce this internal placeholder.
// Mark it as uncertainty before a catalog is projected.
pub(super) const UNKNOWN: &str = "nm_django_implicit_key";

pub(super) fn q(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub(super) fn generated(table: &str, cols: &[&str], suffix: &str) -> Result<String> {
    // Django names_digest uses MD5 solely for compatibility with database names.
    let mut digest = Md5::new();
    digest.update(table);
    for col in cols {
        digest.update(col);
    }
    let [a, b, c, d, ..] = digest.finalize().0;
    let hash = format!("{a:02x}{b:02x}{c:02x}{d:02x}");
    let name = format!("{table}_{}_{hash}{suffix}", cols.join("_"));
    ensure!(name.len() <= 63, "truncated Django object name {name}");
    Ok(name)
}

#[derive(Clone, Default)]
pub(super) struct Field {
    pub col: String,
    pub ty: String,
    pub pk: bool,
    pub auto: bool,
    pub null: bool,
    pub unique: bool,
    pub index: bool,
    pub index_name: Option<String>,
    pub target: Option<(String, String)>,
    pub many: bool,
}

impl Field {
    pub fn implicit(key: Option<ImplicitPrimaryKey>) -> Self {
        use ImplicitPrimaryKey::{AutoField, BigAutoField, SmallAutoField};
        let ty = match key {
            Some(AutoField) => "integer",
            Some(BigAutoField) => "bigint",
            Some(SmallAutoField) => "smallint",
            None => UNKNOWN,
        };
        Self {
            col: "id".into(),
            ty: ty.into(),
            pk: true,
            auto: true,
            ..Self::default()
        }
    }
    pub fn parse(
        models: &Models,
        app: &str,
        table: &Table,
        name: &str,
        expr: &Expr,
    ) -> Result<Self> {
        let (kind, c) = call(expr, "models")?;
        for k in [
            "through",
            "db_default",
            "db_collation",
            "db_table",
            "to_field",
            "parent_link",
        ] {
            ensure!(kw(c, k).is_none(), "unsupported {kind}.{k}");
        }
        let pk = flag(c, "primary_key", false)?;
        let many = kind == "ManyToManyField";
        let fk = matches!(kind, "ForeignKey" | "OneToOneField") || many;
        let unique = flag(c, "unique", false)? || kind == "OneToOneField";
        let col = match kw(c, "db_column") {
            Some(v) => string(v)?.to_owned(),
            None if fk && !many => format!("{name}_id"),
            None => name.to_owned(),
        };
        let mut target = None;
        let ty = match kind {
            "BigAutoField" | "BigIntegerField" => "bigint".into(),
            "AutoField" | "IntegerField" => "integer".into(),
            "SmallAutoField" | "SmallIntegerField" => "smallint".into(),
            "UUIDField" => "uuid".into(),
            "BooleanField" => "boolean".into(),
            "DateTimeField" => "timestamp with time zone".into(),
            "DateField" => "date".into(),
            "TextField" => "text".into(),
            "JSONField" => "jsonb".into(),
            "FloatField" => "double precision".into(),
            "CharField" => match kw(c, "max_length") {
                Some(Expr::NumberLiteral(n)) => {
                    let ruff_python_ast::Number::Int(len) = &n.value else {
                        bail!("invalid length")
                    };
                    format!("varchar({len})")
                }
                None => "varchar".into(),
                _ => bail!("computed max_length"),
            },
            _ if fk => {
                let to = string(arg(c, "to", 0)?).context("swappable or computed model")?;
                let other = if to == "self" {
                    table
                } else {
                    models.get(app, to)?
                };
                let key = other.primary()?;
                if flag(c, "db_constraint", true)? {
                    target = Some((other.name.clone(), key.col.clone()));
                }
                key.ty.clone()
            }
            _ => bail!("custom or unsupported field {kind}"),
        };
        Ok(Self {
            col,
            ty,
            pk,
            auto: kind.ends_with("AutoField"),
            null: flag(c, "null", false)?,
            unique,
            index_name: None,
            index: flag(c, "db_index", fk)? && !pk && !unique,
            target,
            many,
        })
    }
    pub fn definition(&self) -> String {
        let mut sql = format!("{} {}", q(&self.col), self.ty);
        if !self.null {
            sql.push_str(" NOT NULL");
        }
        if self.pk {
            sql.push_str(" PRIMARY KEY");
        } else if self.unique {
            sql.push_str(" UNIQUE");
        }
        if self.auto {
            sql.push_str(" GENERATED BY DEFAULT AS IDENTITY");
        }
        sql
    }
    pub fn extras(&self, name: &str, out: &mut Vec<String>) -> Result<()> {
        let t = q(name);
        let col = q(&self.col);
        if let Some((table, key)) = &self.target {
            let constraint = generated(name, &[&self.col], &format!("_fk_{table}_{key}"))?;
            out.push(format!("ALTER TABLE {t} ADD CONSTRAINT {} FOREIGN KEY ({col}) REFERENCES {} ({}) DEFERRABLE INITIALLY DEFERRED",q(&constraint),q(table),q(key)));
        }
        if self.index {
            out.push(format!(
                "CREATE INDEX {} ON {t} ({col})",
                q(&generated(name, &[&self.col], "")?)
            ));
        }
        if (self.index || self.unique || self.pk)
            && (self.ty == "text" || self.ty.starts_with("varchar"))
        {
            let op = if self.ty == "text" { "text" } else { "varchar" };
            out.push(format!(
                "CREATE INDEX {} ON {t} ({col} {op}_pattern_ops)",
                q(&generated(name, &[&self.col], "_like")?)
            ));
        }
        Ok(())
    }
}
