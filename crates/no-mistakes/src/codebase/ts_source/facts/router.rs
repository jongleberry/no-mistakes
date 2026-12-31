//! Project only the default export of framework configuration modules.
use oxc_ast::ast::{
    ArrayExpressionElement, AssignmentTarget, Expression, ImportDeclarationSpecifier,
    ObjectPropertyKind, Program, Statement, VariableDeclarationKind,
};
use std::path::Path;
mod vite;

#[derive(Default, Debug, Clone)]
pub(crate) struct Config {
    pub remix_plugin: bool,
    pub directory: Option<String>,
    pub files: Vec<String>,
    pub flat: Vec<Flat>,
    pub incomplete: bool,
    pub visited: crate::fx::FxHashSet<String>,
}

#[derive(Default, Debug, Clone)]
pub(crate) struct Flat {
    pub root: Option<String>,
    pub ignored: Vec<String>,
}

pub(crate) fn collect(path: &Path, program: &Program<'_>) -> Option<Box<Config>> {
    let routes = match path.file_stem()?.to_str()? {
        "routes" => true,
        "react-router.config" | "remix.config" | "vite.config" => false,
        _ => return None,
    };
    let mut config = Config::default();
    let default = program.body.iter().find_map(|stmt| match stmt {
        Statement::ExportDefaultDeclaration(d) => d.declaration.as_expression(),
        Statement::ExpressionStatement(s) if !routes => {
            let Expression::AssignmentExpression(a) = &s.expression else {
                return None;
            };
            let AssignmentTarget::StaticMemberExpression(m) = &a.left else {
                return None;
            };
            (m.object.is_specific_id("module") && m.property.name == "exports").then_some(&a.right)
        }
        _ => None,
    });
    if path.file_stem()?.to_str()? == "vite.config" {
        config.remix_plugin = vite::remix(program, default?)?;
        return Some(Box::new(config));
    }
    let result = default.and_then(|expr| {
        if routes {
            config.visit(program, expr, 0)
        } else {
            let flat = config.flat.push_mut(Flat::default());
            options(expr.get_inner_expression(), flat, &mut config.directory)
        }
    });
    config.incomplete |= result.is_none();
    Some(Box::new(config))
}

fn string(expr: &Expression<'_>) -> Option<String> {
    match expr.get_inner_expression() {
        Expression::StringLiteral(s) => Some(s.value.as_str()?.to_owned()),
        _ => None,
    }
}

fn options(expr: &Expression<'_>, flat: &mut Flat, directory: &mut Option<String>) -> Option<()> {
    let Expression::ObjectExpression(obj) = expr else {
        return None;
    };
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return None;
        };
        match p.key.static_name()?.as_str()? {
            "appDirectory" => *directory = Some(string(&p.value)?),
            "rootDirectory" => flat.root = Some(string(&p.value)?),
            "ignoredRouteFiles" => {
                let Expression::ArrayExpression(items) = p.value.get_inner_expression() else {
                    return None;
                };
                flat.ignored = items
                    .elements
                    .iter()
                    .map(|e| string(e.as_expression()?))
                    .collect::<Option<_>>()?;
            }
            "routes" => return None,
            _ => {}
        }
    }
    Some(())
}

fn helper(program: &Program<'_>, name: &str) -> Option<String> {
    for stmt in &program.body {
        let Statement::ImportDeclaration(import) = stmt else {
            continue;
        };
        for spec in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(s) = spec else {
                continue;
            };
            if s.local.name != name || s.import_kind.is_type() || import.import_kind.is_type() {
                continue;
            }
            let original = s.imported.name().to_string();
            return match (import.source.value.as_str()?, original.as_str()) {
                ("@react-router/dev/routes", "route" | "index" | "layout" | "prefix")
                | ("@react-router/fs-routes", "flatRoutes") => Some(original),
                _ => None,
            };
        }
    }
    None
}

impl Config {
    fn visit(&mut self, program: &Program<'_>, expr: &Expression<'_>, depth: usize) -> Option<()> {
        // Bound cyclic aliases as well as deeply nested route definitions.
        if depth > 64 {
            return None;
        }
        match expr.get_inner_expression() {
            Expression::AwaitExpression(a) => self.visit(program, &a.argument, depth + 1),
            Expression::Identifier(id) => {
                if !self.visited.insert(id.name.to_string()) {
                    return Some(());
                }
                for stmt in &program.body {
                    let Statement::VariableDeclaration(d) = stmt else {
                        continue;
                    };
                    if d.kind != VariableDeclarationKind::Const {
                        continue;
                    }
                    for item in &d.declarations {
                        if item
                            .id
                            .get_binding_identifier()
                            .is_some_and(|b| b.name == id.name)
                        {
                            return self.visit(program, item.init.as_ref()?, depth + 1);
                        }
                    }
                }
                None
            }
            Expression::ArrayExpression(a) => {
                for e in &a.elements {
                    let child = match e {
                        ArrayExpressionElement::SpreadElement(s) => &s.argument,
                        _ => e.as_expression()?,
                    };
                    if self.visit(program, child, depth + 1).is_none() {
                        self.incomplete = true;
                    }
                }
                Some(())
            }
            Expression::CallExpression(call) => {
                let Expression::Identifier(id) = call.callee.get_inner_expression() else {
                    return None;
                };
                let kind = helper(program, &id.name)?;
                let arg = |i: usize| call.arguments.get(i)?.as_expression();
                if kind == "flatRoutes" {
                    let mut flat = Flat::default();
                    if !call.arguments.is_empty() {
                        options(arg(0)?.get_inner_expression(), &mut flat, &mut None)?;
                    }
                    self.flat.push(flat);
                    return Some(());
                }
                if kind == "prefix" {
                    return self.visit(program, arg(1)?, depth + 1);
                }
                let i = usize::from(kind == "route");
                self.files.push(string(arg(i)?)?);
                if kind != "index" && call.arguments.len() > i + 1 {
                    let last = arg(call.arguments.len() - 1)?;
                    if !matches!(last.get_inner_expression(), Expression::ObjectExpression(_)) {
                        self.visit(program, last, depth + 1)?;
                    }
                }
                Some(())
            }
            _ => None,
        }
    }
}
