use super::{fastify::option, helpers::binding_name, nestjs::decorator_callee, ServerRouteVisitor};
use crate::server_routes_extract::normalize::join_paths_for_matching;
use oxc_ast::ast::{Argument, ClassElement, Expression, Program, Statement};
use std::collections::HashMap;

// Keep bootstrap ownership local. An unrelated application in another module
// must never change the paths reported for these controllers.
impl ServerRouteVisitor<'_> {
    pub(super) fn apply_mounts(&mut self, program: &Program<'_>) {
        let mut modules = HashMap::new();
        let mut versions = HashMap::new();
        let mut apps = std::collections::BTreeMap::new();
        for stmt in &program.body {
            match stmt {
                Statement::ClassDeclaration(class) => {
                    self.class_mounts(class, &mut modules, &mut versions);
                }
                Statement::VariableDeclaration(vars) => {
                    for var in &vars.declarations {
                        let Some(Expression::AwaitExpression(awaited)) = &var.init else {
                            continue;
                        };
                        let Expression::CallExpression(call) = &awaited.argument else {
                            continue;
                        };
                        let Expression::StaticMemberExpression(member) = &call.callee else {
                            continue;
                        };
                        let Expression::Identifier(factory) = &member.object else {
                            continue;
                        };
                        if member.property.name != "create"
                            || !self.facts.imports.iter().any(|i| {
                                i.source == "@nestjs/core"
                                    && i.imported == "NestFactory"
                                    && i.local == factory.name.as_str()
                            })
                        {
                            continue;
                        }
                        if let (Some(name), Some(Argument::Identifier(module))) =
                            (binding_name(&var.id), call.arguments.first())
                        {
                            apps.insert(name, (module.name.as_str(), Some(String::new()), false));
                        }
                    }
                }
                Statement::ExpressionStatement(stmt) => {
                    let Expression::CallExpression(call) = &stmt.expression else {
                        continue;
                    };
                    let Expression::StaticMemberExpression(member) = &call.callee else {
                        continue;
                    };
                    let Expression::Identifier(receiver) = &member.object else {
                        continue;
                    };
                    let Some((_, prefix, uri)) = apps.get_mut(receiver.name.as_str()) else {
                        continue;
                    };
                    match member.property.name.as_str() {
                        "setGlobalPrefix" => {
                            *prefix = call.arguments.first().and_then(|a| self.literal_arg(a));
                        }
                        "enableVersioning" => {
                            let Some(Argument::ObjectExpression(obj)) = call.arguments.first()
                            else {
                                continue;
                            };
                            if let Ok(Some(Expression::StaticMemberExpression(kind))) =
                                option(obj, "type")
                            {
                                *uri = kind.property.name == "URI"
                                    && matches!(&kind.object,Expression::Identifier(id) if self.nestjs_imported(id.name.as_str(),"VersioningType"));
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        self.expand_mounts(modules, versions, apps);
    }

    fn class_mounts<'a>(
        &self,
        class: &'a oxc_ast::ast::Class<'a>,
        modules: &mut HashMap<&'a str, &'a str>,
        versions: &mut HashMap<(&'a str, usize), Vec<String>>,
    ) {
        let Some(id) = &class.id else { return };
        for (name, _, call) in class.decorators.iter().filter_map(decorator_callee) {
            if !self.nestjs_imported(name, "Module") {
                continue;
            }
            let Some(Argument::ObjectExpression(obj)) = call.arguments.first() else {
                continue;
            };
            let Ok(Some(Expression::ArrayExpression(items))) = option(obj, "controllers") else {
                continue;
            };
            for item in &items.elements {
                if let Some(Expression::Identifier(controller)) = item.as_expression() {
                    modules.insert(controller.name.as_str(), id.name.as_str());
                }
            }
        }
        for element in &class.body.body {
            let ClassElement::MethodDefinition(method) = element else {
                continue;
            };
            let decorators = method.decorators.iter().filter_map(decorator_callee);
            let Some((_, _, version)) = decorators
                .clone()
                .find(|(name, _, _)| self.nestjs_imported(name, "Version"))
            else {
                continue;
            };
            for (_, start, _) in decorators {
                versions.insert(
                    (
                        id.name.as_str(),
                        crate::text::line_number(self.source, start),
                    ),
                    version
                        .arguments
                        .first()
                        .map(|arg| self.literal_args(arg))
                        .unwrap_or_default(),
                );
            }
        }
    }

    fn expand_mounts(
        &mut self,
        modules: HashMap<&str, &str>,
        versions: HashMap<(&str, usize), Vec<String>>,
        apps: std::collections::BTreeMap<String, (&str, Option<String>, bool)>,
    ) {
        for route in std::mem::take(&mut self.facts.routes) {
            let key = route.binding.as_str();
            let mut matched = false;
            for (app, (module, prefix, uri)) in &apps {
                if modules.get(key) != Some(module) {
                    continue;
                }
                matched = true;
                let Some(prefix) = prefix else {
                    self.facts
                        .diagnostics
                        .push((route.line, "Cannot resolve NestJS global prefix".into()));
                    continue;
                };
                let versions = versions.get(&(key, route.line)).filter(|_| *uri);
                let mut binding = self.facts.bindings[key].clone();
                let mut paths = Vec::new();
                for path in &binding.prefixes {
                    if let Some(versions) = versions {
                        for v in versions {
                            paths.push(join_paths_for_matching(
                                &join_paths_for_matching(prefix, &format!("v{v}")),
                                path,
                            ));
                        }
                    } else {
                        paths.push(join_paths_for_matching(prefix, path));
                    }
                }
                if paths.is_empty() {
                    self.facts
                        .diagnostics
                        .push((route.line, "Cannot resolve NestJS version".into()));
                    continue;
                }
                binding.prefixes = paths;
                let mut mounted = route.clone();
                mounted.binding = format!("{key}:{}:{app}", route.line);
                self.facts.bindings.insert(mounted.binding.clone(), binding);
                self.facts.routes.push(mounted);
            }
            if !matched {
                self.facts.routes.push(route);
            }
        }
    }
}
