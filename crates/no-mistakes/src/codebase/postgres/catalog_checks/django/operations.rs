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
            "AlterUniqueTogether" => return self.alter_together(app, c),
            "AlterModelOptions" => {
                self.get(app, text("name", 0)?)?;
                return Ok(String::new());
            }
            "RunPython" if super::together::forward_noop(c) => return Ok(String::new()),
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
        self.change_field(app, key, kind, c, out, model)
    }
    fn change_field(
        &mut self,
        app: &str,
        key: Option<ImplicitPrimaryKey>,
        kind: &str,
        c: &ExprCall,
        out: &mut super::pending::Pending,
        model: &str,
    ) -> Result<String> {
        let table = self.get(app, model)?;
        let t = q(&table.name);
        let text = |k: &str, i| string(arg(c, k, i)?);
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
                self.tables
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
        let table = self
            .tables
            .get_mut(&id(app, model))
            .context("unknown model")?;
        if kind == "AddField" {
            let f = change.context("missing field")?;
            out.field(id(app, model), name, &f);
            let ddl = format!("ALTER TABLE {t} ADD COLUMN {}", f.definition());
            table.fields.insert(name.into(), f);
            return Ok(ddl);
        }
        Self::modify_existing(table, &id(app, model), name, kind, c, out, change)
    }
    fn modify_existing(
        table: &mut super::model::Table,
        model_id: &str,
        name: &str,
        kind: &str,
        c: &ExprCall,
        out: &mut super::pending::Pending,
        change: Option<Field>,
    ) -> Result<String> {
        let t = q(&table.name);
        if kind == "RemoveField" {
            out.change_field(model_id, name, None)?;
        }
        if kind == "RemoveField" && table.joins.remove(name) {
            return Ok(format!(
                "DROP TABLE {} CASCADE",
                q(&format!("{}_{name}", table.name))
            ));
        }
        ensure!(
            kind == "AlterField"
                || !table
                    .together
                    .keys()
                    .flatten()
                    .any(|col| table.fields.get(name).is_some_and(|f| f.col == *col)),
            "field change with unique_together"
        );
        let mut old = table.fields.remove(name).context("unknown field")?;
        let col = q(&old.col);
        match kind {
            "RemoveField" => Ok(format!("ALTER TABLE {t} DROP COLUMN {col} CASCADE")),
            "RenameField" => {
                let new = string(arg(c, "new_name", 2)?)?;
                ensure!(!old.pk, "renamed primary key may have deferred references");
                out.change_field(model_id, name, Some(new))?;
                if !old.explicit_column && old.col == name {
                    old.col = new.into();
                } else if !old.explicit_column && old.col == format!("{name}_id") {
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
