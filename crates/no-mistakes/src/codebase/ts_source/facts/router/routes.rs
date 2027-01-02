use super::{options, Config, Flat};
use oxc_ast::ast::{
    ArrayExpressionElement, CallExpression, Expression, IdentifierReference,
    ImportDeclarationSpecifier, Program, Statement, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn collect_routes(program: &Program<'_>, expr: &Expression<'_>, config: &mut Config) {
    let mut visitor = RouteVisitor {
        config,
        visiting: crate::fx::FxHashSet::default(),
        alias_uses: crate::fx::FxHashMap::default(),
    };
    if visitor.visit(program, expr, 0).is_none() {
        visitor.config.incomplete = true;
    }
    if !visitor.alias_uses.is_empty() {
        let mut counts = RefCounter {
            alias_uses: &visitor.alias_uses,
            totals: crate::fx::FxHashMap::default(),
        };
        counts.visit_program(program);
        if visitor
            .alias_uses
            .iter()
            .any(|(name, used)| counts.totals.get(name).copied().unwrap_or(0) != *used)
        {
            visitor.config.incomplete = true;
        }
    }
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
                (
                    "@react-router/dev/routes" | "@remix-run/route-config",
                    "route" | "index" | "layout" | "prefix",
                )
                | ("@react-router/fs-routes" | "@remix-run/fs-routes", "flatRoutes") => {
                    Some(original)
                }
                _ => None,
            };
        }
    }
    None
}

struct RefCounter<'a> {
    alias_uses: &'a crate::fx::FxHashMap<String, usize>,
    totals: crate::fx::FxHashMap<String, usize>,
}

impl<'a> Visit<'a> for RefCounter<'a> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        let name = id.name.as_str();
        if self.alias_uses.contains_key(name) {
            *self.totals.entry(name.to_owned()).or_insert(0) += 1;
        }
        walk::walk_identifier_reference(self, id);
    }
}

struct RouteVisitor<'a> {
    config: &'a mut Config,
    visiting: crate::fx::FxHashSet<String>,
    alias_uses: crate::fx::FxHashMap<String, usize>,
}

impl RouteVisitor<'_> {
    fn visit(&mut self, program: &Program<'_>, expr: &Expression<'_>, depth: usize) -> Option<()> {
        // Bound cyclic aliases as well as deeply nested route definitions.
        if depth > 64 {
            return None;
        }
        match expr.get_inner_expression() {
            Expression::AwaitExpression(a) => self.visit(program, &a.argument, depth + 1),
            Expression::Identifier(id) => {
                let name = id.name.to_string();
                if !self.visiting.insert(name.clone()) {
                    return Some(());
                }
                let init = program.body.iter().find_map(|stmt| {
                    let Statement::VariableDeclaration(d) = stmt else {
                        return None;
                    };
                    if d.kind != VariableDeclarationKind::Const {
                        return None;
                    }
                    d.declarations.iter().find_map(|item| {
                        item.id
                            .get_binding_identifier()
                            .is_some_and(|b| b.name == id.name)
                            .then_some(item.init.as_ref()?)
                    })
                });
                let result = if let Some(init) = init {
                    *self.alias_uses.entry(name.clone()).or_insert(0) += 1;
                    self.visit(program, init, depth + 1)
                } else {
                    None
                };
                self.visiting.remove(&name);
                result
            }
            Expression::ArrayExpression(a) => {
                for e in &a.elements {
                    let child = match e {
                        ArrayExpressionElement::SpreadElement(s) => &s.argument,
                        _ => e.as_expression()?,
                    };
                    if self.visit(program, child, depth + 1).is_none() {
                        self.config.incomplete = true;
                    }
                }
                Some(())
            }
            Expression::CallExpression(call) => self.registration(program, call, depth + 1),
            _ => None,
        }
    }

    fn registration(
        &mut self,
        program: &Program<'_>,
        call: &CallExpression<'_>,
        depth: usize,
    ) -> Option<()> {
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        let kind = helper(program, &id.name)?;
        let arg = |i: usize| call.arguments.get(i)?.as_expression();
        if kind == "flatRoutes" {
            let mut flat = Flat::default();
            if !call.arguments.is_empty() {
                options::parse_flat(arg(0)?.get_inner_expression(), &mut flat);
            }
            if flat.root_unknown {
                self.config.incomplete = true;
            }
            self.config.flat.push(flat);
            return Some(());
        }
        if kind == "prefix" {
            return self.visit(program, arg(1)?, depth);
        }
        let i = usize::from(kind == "route");
        self.config.files.push(options::string(arg(i)?)?);
        if kind != "index" && call.arguments.len() > i + 1 {
            let last = arg(call.arguments.len() - 1)?;
            if !matches!(last.get_inner_expression(), Expression::ObjectExpression(_)) {
                self.visit(program, last, depth)?;
            }
        }
        Some(())
    }
}
