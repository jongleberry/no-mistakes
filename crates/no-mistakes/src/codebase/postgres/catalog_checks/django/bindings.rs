use super::{
    super::CatalogCheckInputs,
    ast::{call, string},
};
use anyhow::{bail, ensure, Context, Result};
use ruff_python_ast::{Expr, ExprCall, ModModule, Stmt};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn field_import(stmt: &Stmt) -> bool {
    matches!(stmt,Stmt::ImportFrom(i) if i.level==0 && i.module.as_ref().is_some_and(|m|matches!(m.as_str(),"django.db.models"|"django.db.models.fields"|"django.db.models.fields.related")))
}

#[derive(Default)]
pub(super) struct Bindings {
    fields: BTreeMap<String, String>,
    user: Option<String>,
    models: bool,
}

impl Bindings {
    pub fn new(module: &ModModule, user: Option<&str>) -> Self {
        let mut result = Self::default();
        for stmt in &module.body {
            if matches!(stmt,Stmt::ClassDef(c) if c.name.as_str()=="Migration") {
                break;
            }
            if let Stmt::Assign(a) = stmt {
                for target in &a.targets {
                    if let Expr::Name(n) = target {
                        result.forget(n.id.as_str());
                    }
                }
            }
            let Stmt::ImportFrom(i) = stmt else { continue };
            if i.level != 0 {
                continue;
            }
            for alias in &i.names {
                let name = alias.name.as_str();
                let local = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                result.forget(local);
                if field_import(stmt) {
                    result.fields.insert(local.into(), name.into());
                } else if let Some(m) = &i.module {
                    match (m.as_str(), name, local) {
                        ("django.conf", "settings", "settings") => {
                            result.user = user.map(str::to_owned)
                        }
                        ("django.db", "models", "models") => result.models = true,
                        _ => (),
                    }
                }
            }
        }
        result
    }
    fn forget(&mut self, name: &str) {
        self.fields.remove(name);
        match name {
            "models" => self.models = false,
            "settings" => self.user = None,
            _ => (),
        }
    }

    pub fn field<'a>(&'a self, expr: &'a Expr) -> Result<(&'a str, &'a ExprCall)> {
        if let Expr::Call(c) = expr {
            if let Expr::Name(n) = c.func.as_ref() {
                ensure!(
                    c.arguments.keywords.iter().all(|k| k.arg.is_some()),
                    "dynamic field"
                );
                return Ok((
                    self.fields
                        .get(n.id.as_str())
                        .context("custom or computed field")?,
                    c,
                ));
            }
        }
        ensure!(self.models, "missing django.db models import");
        call(expr, "models")
    }
    pub fn user(&self, expr: &Expr) -> Result<&str> {
        ensure!(
            matches!(expr,Expr::Attribute(a) if a.attr.as_str()=="AUTH_USER_MODEL" && matches!(a.value.as_ref(),Expr::Name(n) if n.id.as_str()=="settings")),
            "unsupported swappable setting"
        );
        self.user.as_deref().context(
            "settings.AUTH_USER_MODEL requires a literal djangoAuthUserModel or djangoSettingsPath",
        )
    }
    pub fn target<'a>(&'a self, expr: &'a Expr) -> Result<&'a str> {
        string(expr).or_else(|_| self.user(expr))
    }
}

pub(super) fn configured_user(
    input: &CatalogCheckInputs<'_>,
    projects: &[String],
) -> Result<Option<String>> {
    let mut users = BTreeSet::new();
    for name in projects {
        let project = &input.config.projects[name];
        let Some(pg) = &project.postgres else {
            continue;
        };
        if pg.django_migrations.is_empty() {
            continue;
        }
        if let Some(user) = &pg.django_auth_user_model {
            users.insert(user.clone());
        }
        if let Some(path) = &pg.django_settings_path {
            let root = crate::config::v2::postgres_root_prefix(project.root.as_deref())
                .unwrap_or_default();
            let root = input.root.join(root);
            let path = crate::codebase::ts_resolver::normalize_path(&root.join(path));
            ensure!(
                path.starts_with(root) && input.sources.inventory().id_for_path(&path).is_some(),
                "djangoSettingsPath is outside the selected files"
            );
            let source = input.sources.read_source_path(&path)?;
            let module = input
                .sources
                .python_module(&path, &source)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            users.insert(literal_user(&module)?.to_owned());
        }
    }
    ensure!(users.len() <= 1, "conflicting AUTH_USER_MODEL settings");
    let user = users.pop_first();
    if let Some(name) = &user {
        ensure!(
            name.split_once('.')
                .is_some_and(|(app, model)| !app.is_empty()
                    && !model.is_empty()
                    && !model.contains('.')),
            "expected app.model for AUTH_USER_MODEL"
        );
    }
    Ok(user)
}

fn literal_user(module: &ModModule) -> Result<&str> {
    let mut found = None;
    for stmt in &module.body {
        match stmt {
            Stmt::Assign(a) if matches!(a.targets.as_slice(),[Expr::Name(n)] if n.id.as_str()=="AUTH_USER_MODEL") =>
            {
                ensure!(found.is_none(), "multiple AUTH_USER_MODEL assignments");
                found = Some(string(&a.value)?);
            }
            Stmt::Assign(_) | Stmt::Import(_) | Stmt::ImportFrom(_) => (),
            _ => bail!("dynamic Django settings"),
        }
    }
    found.context("missing literal AUTH_USER_MODEL")
}
