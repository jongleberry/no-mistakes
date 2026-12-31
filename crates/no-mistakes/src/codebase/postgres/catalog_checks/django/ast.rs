// cspell:ignore elts
use anyhow::{bail, Context, Result};
use ruff_python_ast::{Expr, ExprCall, ModModule, Stmt};

pub(super) fn string(expr: &Expr) -> Result<&str> {
    let Expr::StringLiteral(s) = expr else {
        bail!("expected a literal string")
    };
    Ok(s.value.to_str())
}

pub(super) fn list(expr: &Expr) -> Result<&[Expr]> {
    match expr {
        Expr::List(v) => Ok(&v.elts),
        Expr::Tuple(v) => Ok(&v.elts),
        _ => bail!("expected a literal sequence"),
    }
}

pub(super) fn call<'a>(expr: &'a Expr, module: &str) -> Result<(&'a str, &'a ExprCall)> {
    let Expr::Call(c) = expr else {
        bail!("computed operation or field")
    };
    let Expr::Attribute(a) = c.func.as_ref() else {
        bail!("custom operation or field")
    };
    if !matches!(a.value.as_ref(), Expr::Name(n) if n.id.as_str()==module)
        || c.arguments.keywords.iter().any(|k| k.arg.is_none())
    {
        bail!("custom or dynamic {}", a.attr);
    }
    Ok((a.attr.as_str(), c))
}

pub(super) fn arg<'a>(c: &'a ExprCall, key: &str, i: usize) -> Result<&'a Expr> {
    c.arguments
        .find_argument_value(key, i)
        .with_context(|| format!("missing {key}"))
}

pub(super) fn kw<'a>(c: &'a ExprCall, key: &str) -> Option<&'a Expr> {
    c.arguments.find_keyword(key).map(|k| &k.value)
}

pub(super) fn flag(c: &ExprCall, key: &str, default: bool) -> Result<bool> {
    match kw(c, key) {
        None => Ok(default),
        Some(Expr::BooleanLiteral(b)) => Ok(b.value),
        _ => bail!("computed {key}"),
    }
}

pub(super) fn migration(module: &ModModule) -> Result<(&[Expr], &[Expr])> {
    let imported = |name: &str| {
        module.body.iter().any(|s| {
            matches!(s,Stmt::ImportFrom(i)
        if i.level==0 && i.module.as_ref().is_some_and(|m|m.as_str()=="django.db")
        && i.names.iter().any(|a|a.name.as_str()==name && a.asname.is_none()))
        })
    };
    anyhow::ensure!(
        imported("migrations"),
        "expected django.db migrations import"
    );
    let mut statements = module.body.iter();
    let class = statements
        .find_map(|s| match s {
            Stmt::ClassDef(c) if c.name.as_str() == "Migration" => Some(c),
            _ => None,
        })
        .context("missing Migration class")?;
    use ruff_python_ast::visitor::Visitor;
    let mut references = MigrationReference(false);
    for statement in statements {
        references.visit_stmt(statement);
    }
    anyhow::ensure!(
        !references.0,
        "module statement references Migration after its definition"
    );
    let standard_base=class.bases().iter().any(|b| matches!(b,Expr::Attribute(a)
        if a.attr.as_str()=="Migration" && matches!(a.value.as_ref(),Expr::Name(n) if n.id.as_str()=="migrations")));
    anyhow::ensure!(standard_base, "unexpected Migration base");
    let mut dependencies = None;
    let mut operations = None;
    for s in &class.body {
        let Stmt::Assign(a) = s else {
            bail!("dynamic Migration body")
        };
        let [Expr::Name(n)] = a.targets.as_slice() else {
            bail!("dynamic Migration assignment")
        };
        match n.id.as_str() {
            "dependencies" => dependencies = Some(list(&a.value)?),
            "operations" => operations = Some(list(&a.value)?),
            "initial" | "atomic" => (),
            other => bail!("unsupported Migration.{other}"),
        }
    }
    let ops = operations.context("missing operations")?;
    if !imported("models")
        && !module.body.iter().any(super::bindings::field_import)
        && ops.iter().any(|op| {
            matches!(
                call(op, "migrations"),
                Ok((
                    "CreateModel" | "AddField" | "AlterField" | "AddIndex" | "AddConstraint",
                    _
                ))
            )
        })
    {
        bail!("missing django.db models import")
    }
    Ok((dependencies.context("missing dependencies")?, ops))
}

struct MigrationReference(bool);

impl<'a> ruff_python_ast::visitor::Visitor<'a> for MigrationReference {
    fn visit_expr(&mut self, expr: &'a Expr) {
        self.0 |= matches!(expr,Expr::Name(n) if n.id.as_str()=="Migration");
        ruff_python_ast::visitor::walk_expr(self, expr);
    }
}
