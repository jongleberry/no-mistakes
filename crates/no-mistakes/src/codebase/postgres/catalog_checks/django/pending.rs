use super::field::{generated, Field};
use super::model::Models;
use anyhow::{ensure, Context, Result};

// Django emits implicit indexes and FKs when the schema editor closes. Keep
// their logical owners until then, so earlier renames and drops take effect.
#[derive(Default)]
pub(super) struct Pending {
    pub line: usize,
    fields: Vec<(String, String, usize)>,
    objects: Vec<(usize, String)>,
    pub other: Vec<String>,
}

impl Pending {
    pub fn field(&mut self, model: String, name: &str, field: &Field) {
        if field.index || field.target.is_some() || field.pk || field.unique {
            self.fields.push((model, name.to_owned(), self.line));
        }
    }

    pub fn change_model(&mut self, old: &str, new: Option<&str>) -> Result<()> {
        ensure!(
            self.objects.is_empty(),
            "model change with pending join or explicit object"
        );
        self.fields.retain_mut(|(model, _, _)| {
            if model == old {
                let Some(to) = new else { return false };
                *model = to.to_owned();
            }
            true
        });
        Ok(())
    }

    pub fn change_field(&mut self, model: &str, old: &str, new: Option<&str>) -> Result<()> {
        ensure!(
            self.objects.is_empty(),
            "field change with pending join or explicit object"
        );
        self.fields.retain_mut(|(owner, name, _)| {
            if owner == model && name == old {
                let Some(to) = new else { return false };
                *name = to.to_owned();
            }
            true
        });
        Ok(())
    }

    pub fn end_operation(&mut self) {
        self.objects
            .extend(self.other.drain(..).map(|sql| (self.line, sql)));
    }
    pub fn finish(self, models: &mut Models) -> Result<Vec<(usize, String)>> {
        let mut sql = Vec::new();
        for (owner, name, line) in self.fields {
            let table = models
                .tables
                .get_mut(&owner)
                .context("unresolved deferred table")?;
            let field = table
                .fields
                .get_mut(&name)
                .context("unresolved deferred column")?;
            let mut extras = Vec::new();
            field.extras(&table.name, &mut extras)?;
            sql.extend(extras.into_iter().map(|ddl| (line, ddl)));
            field.remember_index(&table.name)?;
        }
        sql.extend(self.objects);
        Ok(sql)
    }
}

impl Field {
    pub fn remember_index(&mut self, table: &str) -> Result<()> {
        if self.index && self.index_name.is_none() {
            self.index_name = Some(generated(table, &[&self.col], "")?);
        }
        Ok(())
    }
}

use super::{
    ast::{arg, string},
    field::q,
    model::id,
};
use ruff_python_ast::ExprCall;
impl Models {
    pub fn change_model(
        &mut self,
        app: &str,
        kind: &str,
        c: &ExprCall,
        out: &mut Pending,
    ) -> Result<String> {
        let text = |k: &str, i| string(arg(c, k, i)?);

        let old = text(
            if kind == "DeleteModel" {
                "name"
            } else {
                "old_name"
            },
            0,
        )?;
        let mut table = self.tables.remove(&id(app, old)).context("unknown model")?;
        let t = q(&table.name);
        if kind == "DeleteModel" {
            out.change_model(&id(app, old), None)?;
            self.retarget(&table.name, None);
            let mut drops = table
                .joins
                .iter()
                .map(|n| format!("DROP TABLE {} CASCADE", q(&format!("{}_{n}", table.name))))
                .collect::<Vec<_>>();
            drops.push(format!("DROP TABLE {t} CASCADE"));
            return Ok(drops.join("; "));
        }
        ensure!(table.together.is_empty(), "rename with unique_together");
        ensure!(table.joins.is_empty(), "rename with implicit join tables");
        let new = text("new_name", 1)?;
        out.change_model(&id(app, old), Some(&id(app, new)))?;
        let previous = table.name.clone();
        let result = if table.custom {
            String::new()
        } else {
            table.name = format!("{app}_{}", new.to_lowercase());
            format!("ALTER TABLE {t} RENAME TO {}", q(&table.name))
        };
        table.id = id(app, new);
        self.tables.insert(table.id.clone(), table);
        self.retarget(&previous, Some(&self.get(app, new)?.name.clone()));
        Ok(result)
    }

    fn retarget(&mut self, old: &str, new: Option<&str>) {
        for table in self.tables.values_mut() {
            for field in table.fields.values_mut() {
                if let Some((target, column)) = &field.target {
                    if target == old {
                        field.target = new.map(|name| (name.to_owned(), column.clone()));
                    }
                }
            }
        }
    }
}

// Each generated SQL line belongs to the operation that declared the object.
#[derive(Default)]
pub(super) struct Generated {
    pub sql: String,
    pub lines: Vec<usize>,
}

impl Generated {
    pub fn push(&mut self, line: usize, ddl: &str) {
        self.lines
            .extend(std::iter::repeat_n(line, ddl.matches('\n').count() + 1));
        self.sql.push_str(ddl);
        self.sql.push_str(";\n");
    }
}
