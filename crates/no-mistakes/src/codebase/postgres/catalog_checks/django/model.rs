// cspell:ignore rsplit
use super::{
    ast::{arg, call, flag, list, string},
    field::{generated, q, Field},
};
use crate::config::v2::schema::ImplicitPrimaryKey;
use anyhow::{ensure, Context, Result};
use ruff_python_ast::{Expr, ExprCall};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Models(pub BTreeMap<String, Table>);

#[derive(Default)]
pub(super) struct Table {
    pub name: String,
    pub id: String,
    pub fields: BTreeMap<String, Field>,
    pub custom: bool,
    pub joins: std::collections::BTreeSet<String>,
}

pub(super) fn id(app: &str, name: &str) -> String {
    if name.contains('.') {
        name.to_lowercase()
    } else {
        format!("{app}.{}", name.to_lowercase())
    }
}

impl Models {
    pub fn get(&self, app: &str, name: &str) -> Result<&Table> {
        self.0
            .get(&id(app, name))
            .with_context(|| format!("unresolved model {name}"))
    }

    pub fn create(
        &mut self,
        app: &str,
        key: Option<ImplicitPrimaryKey>,
        c: &ExprCall,
        out: &mut super::pending::Pending,
    ) -> Result<String> {
        let name = string(arg(c, "name", 0)?)?.to_lowercase();
        let mut table = Table {
            name: format!("{app}_{name}"),
            id: id(app, &name),
            ..Table::default()
        };
        let mut options = Vec::new();
        if let Some(opt) = c.arguments.find_argument_value("options", 2) {
            let Expr::Dict(opts) = opt else {
                anyhow::bail!("computed model options")
            };
            for item in &opts.items {
                match string(item.key.as_ref().context("computed options")?)? {
                    "db_table" => {
                        table.name = string(&item.value)?.into();
                        table.custom = true;
                    }
                    "indexes" | "constraints" => options.extend(list(&item.value)?),
                    "verbose_name"
                    | "verbose_name_plural"
                    | "ordering"
                    | "permissions"
                    | "abstract" => (),
                    other => anyhow::bail!("unsupported model option {other}"),
                }
            }
        }
        let mut columns = vec![];
        let mut many = vec![];
        let fields = list(arg(c, "fields", 1)?)?;
        // Self references can precede the primary key in the field list.
        table.prepare_key(self, app, fields, key, &mut columns)?;
        for entry in fields {
            let [n, v] = list(entry)? else {
                anyhow::bail!("invalid field")
            };
            let n = string(n)?;
            let field = if let Some(pk) = table.fields.get(n) {
                ensure!(
                    pk.pk && flag(call(v, "models")?.1, "primary_key", false)?,
                    "ambiguous id"
                );
                pk.clone()
            } else {
                Field::parse(self, app, &table, n, v)?
            };
            if field.many {
                many.push((n, v));
                continue;
            }
            columns.push(field.definition());
            out.field(id(app, &name), n, &field);
            table.fields.insert(n.to_owned(), field);
        }
        let mut sql = vec![format!(
            "CREATE TABLE {} ({})",
            q(&table.name),
            columns.join(", ")
        )];
        for expr in options {
            out.other.push(table.object(expr)?);
        }
        for (n, v) in many {
            sql.push(self.join(app, key, &table, (&name, n), v, &mut out.other)?);
            table.joins.insert(n.into());
        }
        self.0.insert(id(app, &name), table);
        Ok(sql.join("; "))
    }

    pub fn join(
        &self,
        app: &str,
        key: Option<ImplicitPrimaryKey>,
        table: &Table,
        (model, field_name): (&str, &str),
        expression: &Expr,
        out: &mut Vec<String>,
    ) -> Result<String> {
        let (_, relation) = call(expression, "models")?;
        let to = string(arg(relation, "to", 0)?)?;
        let other = if to == "self" || id(app, to) == table.id {
            table
        } else {
            self.get(app, to)?
        };
        let target = to.rsplit('.').next().unwrap_or(to).to_lowercase();
        let (source_id, target_id) = if table.name == other.name {
            (format!("from_{model}_id"), format!("to_{model}_id"))
        } else {
            (format!("{model}_id"), format!("{target}_id"))
        };
        let name = format!("{}_{field_name}", table.name);
        let unique = generated(&name, &[&source_id, &target_id], "_uniq")?;
        out.push(format!(
            "ALTER TABLE {} ADD CONSTRAINT {} UNIQUE ({}, {})",
            q(&name),
            q(&unique),
            q(&source_id),
            q(&target_id)
        ));
        let mut cols = vec![Field::implicit(key).definition()];
        for (col, t) in [(source_id, table), (target_id, other)] {
            let pk = t.primary()?;
            let field = Field {
                col,
                ty: pk.ty.clone(),
                target: flag(relation, "db_constraint", true)?
                    .then(|| (t.name.clone(), pk.col.clone())),
                index: true,
                ..Field::default()
            };
            cols.push(field.definition());
            field.extras(&name, out)?;
        }
        Ok(format!("CREATE TABLE {} ({})", q(&name), cols.join(", ")))
    }
}

impl Table {
    fn prepare_key(
        &mut self,
        models: &Models,
        app: &str,
        fields: &[Expr],
        key: Option<ImplicitPrimaryKey>,
        columns: &mut Vec<String>,
    ) -> Result<()> {
        for entry in fields {
            let [n, v] = list(entry)? else {
                anyhow::bail!("invalid field")
            };
            let (_, c) = call(v, "models")?;
            if flag(c, "primary_key", false)? {
                let name = string(n)?;
                let pk = Field::parse(models, app, self, name, v)?;
                self.fields.insert(name.to_owned(), pk);
                return Ok(());
            }
        }
        let pk = Field::implicit(key);
        columns.push(pk.definition());
        self.fields.insert("id".into(), pk);
        Ok(())
    }

    pub fn primary(&self) -> Result<&Field> {
        self.fields
            .values()
            .find(|f| f.pk)
            .context("missing primary key")
    }
}
