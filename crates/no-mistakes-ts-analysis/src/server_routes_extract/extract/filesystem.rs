use super::{fastify::option, ServerRouteVisitor};
use crate::server_routes_extract::model::FilesystemFacts;
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use oxc_ast::ast::{Declaration, Expression, Program, Statement};
use oxc_span::GetSpan;

impl ServerRouteVisitor<'_> {
    pub(super) fn filesystem_facts(&mut self, program: &Program<'_>) {
        let Some(name) = self.path.file_name().and_then(|s| s.to_str()) else {
            return;
        };
        if name.starts_with("svelte.config.") || name.starts_with("astro.config.") {
            let settings = config(program, name.starts_with("astro.")).unwrap_or_else(|offset| {
                FilesystemFacts::InvalidConfig(crate::text::line_number(self.source, offset))
            });
            self.facts.filesystem = Some(Box::new(settings));
            return;
        }
        let kit = matches!(name, "+server.ts" | "+server.js");
        if !kit
            && (!(name.ends_with(".ts") || name.ends_with(".js"))
                || name.ends_with(".d.ts")
                || !self.path.iter().any(|part| part == "pages"))
        {
            return;
        }
        let mut handlers = Vec::new();
        let mut star_reexport_lines = Vec::new();
        let mut record = |name: &str, start| {
            let method = match name {
                "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS" | "HEAD" | "QUERY" => name,
                "fallback" if kit => "*",
                "ALL" if !kit => "*",
                _ => return,
            };
            handlers.push((
                method.to_ascii_lowercase(),
                crate::text::line_number(self.source, start),
            ));
        };
        for statement in &program.body {
            let specs = match statement {
                Statement::ExportDeclaration(export) => {
                    match &export.declaration {
                        Declaration::FunctionDeclaration(f) if f.body.is_some() => {
                            if let Some(id) = &f.id {
                                record(&id.name, f.span.start);
                            }
                        }
                        Declaration::VariableDeclaration(vars) if !vars.declare => {
                            for var in &vars.declarations {
                                for id in var.id.get_binding_identifiers() {
                                    record(&id.name, id.span.start);
                                }
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                Statement::ExportNamedDeclaration(e) if !e.export_kind.is_type() => &e.specifiers,
                Statement::ExportFromDeclaration(e) if !e.export_kind.is_type() => &e.specifiers,
                Statement::ExportAllDeclaration(e)
                    if !e.export_kind.is_type() && e.exported.is_none() =>
                {
                    star_reexport_lines.push(crate::text::line_number(self.source, e.span.start));
                    continue;
                }
                _ => continue,
            };
            for spec in specs.iter().filter(|s| !s.export_kind.is_type()) {
                record(&module_export_name(&spec.exported), spec.span().start);
            }
        }
        if !handlers.is_empty() || !star_reexport_lines.is_empty() {
            self.facts.filesystem = Some(Box::new(FilesystemFacts::Handlers {
                kit,
                handlers,
                star_reexport_lines,
            }));
        }
    }
}

fn config(program: &Program<'_>, astro: bool) -> Result<FilesystemFacts, u32> {
    let mut value = program
        .body
        .iter()
        .find_map(|statement| match statement {
            Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression(),
            _ => None,
        })
        .ok_or(0u32)?
        .get_inner_expression();
    if let Expression::Identifier(id) = value {
        value = program
            .body
            .iter()
            .find_map(|statement| {
                let Statement::VariableDeclaration(vars) = statement else {
                    return None;
                };
                vars.declarations.iter().find_map(|var| {
                    (var.id.get_binding_identifier()?.name == id.name).then_some(var.init.as_ref()?)
                })
            })
            .ok_or(id.span.start)?
            .get_inner_expression();
    }
    if let Expression::CallExpression(call) = value {
        if !matches!(&call.callee, Expression::Identifier(id) if id.name == "defineConfig") {
            return Err(call.span.start);
        }
        value = call
            .arguments
            .first()
            .and_then(|arg| arg.as_expression())
            .ok_or(call.span.start)?
            .get_inner_expression();
    }
    let (directory, base) = if astro {
        (
            string(value, &["srcDir"], "src")?,
            string(value, &["base"], "")?,
        )
    } else {
        (
            string(value, &["kit", "files", "routes"], "src/routes")?,
            string(value, &["kit", "paths", "base"], "")?,
        )
    };
    Ok(FilesystemFacts::Config { directory, base })
}

fn string<'a>(mut value: &'a Expression<'a>, keys: &[&str], default: &str) -> Result<String, u32> {
    for key in keys {
        let Expression::ObjectExpression(obj) = value else {
            return Err(value.span().start);
        };
        let Some(next) = option(obj, key).map_err(|()| obj.span.start)? else {
            return Ok(default.into());
        };
        value = next.get_inner_expression();
    }
    let Expression::StringLiteral(s) = value else {
        return Err(value.span().start);
    };
    Ok(js_literal(s).into_owned())
}
