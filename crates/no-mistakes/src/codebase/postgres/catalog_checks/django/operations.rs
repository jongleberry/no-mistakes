use super::{
    ast::{arg, string},
    field::{q, Field},
    model::{id, Models},
};
use crate::config::v2::schema::ImplicitPrimaryKey;
use anyhow::{bail, ensure, Context, Result};
use ruff_python_ast::ExprCall;

impl Models {
    pub fn apply(
        &mut self,
        app: &str,
        key: Option<ImplicitPrimaryKey>,
        kind: &str,
        c: &ExprCall,
        out: &mut super::pending::Pending,
    ) -> Result<String> {
        let text = |k: &str, i| string(arg(c, k, i)?);
        match kind {
            "RunSQL" => {
                ensure!(
                    c.arguments
                        .find_argument_value("state_operations", 2)
                        .is_none(),
                    "RunSQL with state operations"
                );
                let sql = text("sql", 0)?;
                ensure!(
                    !sql.to_ascii_lowercase().contains(super::field::UNKNOWN),
                    "reserved implicit type in RunSQL"
                );
                return Ok(format!("{sql}\n"));
            }
            "CreateModel" => return self.create(app, key, c, out),
            "RenameModel" | "DeleteModel" => return self.change_model(app, kind, c, out),
            "RunPython" | "SeparateDatabaseAndState" => bail!("opaque database operation"),
            _ => (),
        }
        let model = text("model_name", 0)?;
        let table = self.get(app, model)?;
        let t = q(&table.name);
        match kind {
            "AddIndex" => return table.object(arg(c, "index", 1)?),
            "AddConstraint" => return table.object(arg(c, "constraint", 1)?),
            "RemoveConstraint" => {
                return Ok(format!(
                    "ALTER TABLE {t} DROP CONSTRAINT {}",
                    q(text("name", 1)?)
                ))
            }
            "RemoveIndex" => return Ok(format!("DROP INDEX IF EXISTS {}", q(text("name", 1)?))),
            _ => (),
        }
        let name = text(
            if kind == "RenameField" {
                "old_name"
            } else {
                "name"
            },
            1,
        )?;
        let change = if matches!(kind, "AddField" | "AlterField") {
            let v = arg(c, "field", 2)?;
            let f = Field::parse(self, app, table, name, v)?;
            if f.many {
                ensure!(kind == "AddField", "alter many-to-many");
                let sql = self.join(
                    app,
                    key,
                    table,
                    (&model.to_lowercase(), name),
                    v,
                    &mut out.other,
                )?;
                self.0
                    .get_mut(&id(app, model))
                    .context("unknown model")?
                    .joins
                    .insert(name.into());
                return Ok(sql);
            }
            Some(f)
        } else {
            None
        };
        let table = self.0.get_mut(&id(app, model)).context("unknown model")?;
        if kind == "AddField" {
            let f = change.context("missing field")?;
            out.field(id(app, model), name, &f);
            let ddl = format!("ALTER TABLE {t} ADD COLUMN {}", f.definition());
            table.fields.insert(name.into(), f);
            return Ok(ddl);
        }
        if kind == "RemoveField" {
            out.change_field(&id(app, model), name, None)?;
        }
        if kind == "RemoveField" && table.joins.remove(name) {
            return Ok(format!(
                "DROP TABLE {} CASCADE",
                q(&format!("{}_{name}", table.name))
            ));
        }
        let mut old = table.fields.remove(name).context("unknown field")?;
        let col = q(&old.col);
        match kind {
            "RemoveField" => Ok(format!("ALTER TABLE {t} DROP COLUMN {col} CASCADE")),
            "RenameField" => {
                let new = text("new_name", 2)?;
                ensure!(!old.pk, "renamed primary key may have deferred references");
                out.change_field(&id(app, model), name, Some(new))?;
                if old.col == name {
                    old.col = new.into();
                } else if old.col == format!("{name}_id") {
                    old.col = format!("{new}_id");
                }
                let next = q(&old.col);
                table.fields.insert(new.into(), old);
                Ok(if col == next {
                    String::new()
                } else {
                    format!("ALTER TABLE {t} RENAME COLUMN {col} TO {next}")
                })
            }
            "AlterField" => {
                let mut next = change.context("missing field")?;
                let ddl = old.alter(&next, &table.name)?;
                if old.index && next.index {
                    next.index_name = old.index_name;
                }
                next.remember_index(&table.name)?;
                table.fields.insert(name.into(), next);
                Ok(ddl)
            }
            _ => bail!("unsupported operation {kind}"),
        }
    }
}

impl Field {
    fn alter(&self, next: &Self, name: &str) -> Result<String> {
        ensure!(
            self.pk == next.pk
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
            next.extras(name, &mut ddl)?;
        }
        Ok(ddl.join("; "))
    }
}
