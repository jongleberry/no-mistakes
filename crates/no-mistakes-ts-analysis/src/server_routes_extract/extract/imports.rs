use super::{
    commonjs::{commonjs_property_is_framework, is_client_http_module},
    helpers::binding_names,
    ServerRouteVisitor,
};
use crate::server_routes_extract::model::ImportBinding;
use oxc_ast::ast::{
    BindingPattern, Expression, ImportDeclarationSpecifier, TSImportEqualsDeclaration,
};

fn import_names(specifier: &ImportDeclarationSpecifier<'_>) -> (String, String) {
    match specifier {
        ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
            (spec.local.name.to_string(), "default".to_string())
        }
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
            (spec.local.name.to_string(), "*".to_string())
        }
        ImportDeclarationSpecifier::ImportSpecifier(spec) => (
            spec.local.name.to_string(),
            super::helpers::module_export_name(&spec.imported),
        ),
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn record_import(
        &mut self,
        source: &str,
        specifier: &ImportDeclarationSpecifier<'_>,
    ) {
        let (local, imported) = import_names(specifier);
        self.const_strings.bind_mock_http(source, &imported, &local);
        let mut is_bun_binding = false;
        match source {
            "bun" if imported == "serve" => {
                self.bun.bun_serve_names.insert(local.clone());
                is_bun_binding = true;
            }
            "bun" if imported == "default" || imported == "*" => {
                self.bun.bun_module_names.insert(local.clone());
                is_bun_binding = true;
            }
            "express" if imported == "default" || imported == "Router" || imported == "*" => {
                self.express_names.insert(local.clone());
            }
            "fastify"
                if imported == "default" || imported == "fastify" || imported == "Fastify" =>
            {
                self.fastify_names.insert(local.clone());
            }
            "hono" | "@hono/hono" if imported == "Hono" => {
                self.hono_names.insert(local.clone());
            }
            "@koa/router" | "koa-router" if imported == "default" || imported == "Router" => {
                self.koa_router_names.insert(local.clone());
            }
            "koa-path-match" | "@koa/path-match" if imported == "default" => {
                self.path_match_names.insert(local.clone());
            }
            "@jongleberry/api-server" | "api-server" if imported == "createApp" => {
                self.api_server_names.insert(local.clone());
            }
            _ => {}
        }
        if is_client_http_module(source) {
            self.client_http_names.insert(local.clone());
        }
        if !is_bun_binding {
            self.bun.note_lexical_binding(&local);
        }
        self.facts.imports.push(ImportBinding {
            local,
            imported,
            source: source.to_string(),
        });
    }

    pub(super) fn record_commonjs_module(&mut self, local: &str, source: &str) {
        match source {
            "@fastify/autoload" | "fastify-plugin" | "path" | "node:path" => {
                self.facts.imports.push(ImportBinding {
                    local: local.to_owned(),
                    imported: "default".into(),
                    source: source.to_owned(),
                });
            }
            "bun" => {
                self.bun.bun_module_names.insert(local.to_string());
            }
            "express" => {
                self.express_names.insert(local.to_string());
            }
            "fastify" => {
                self.fastify_names.insert(local.to_string());
            }
            "hono" | "@hono/hono" => {
                self.hono_names.insert(local.to_string());
            }
            "@koa/router" | "koa-router" => {
                self.koa_router_names.insert(local.to_string());
            }
            "koa-path-match" | "@koa/path-match" => {
                self.path_match_names.insert(local.to_string());
            }
            "@jongleberry/api-server" | "api-server" => {
                self.api_server_names.insert(local.to_string());
            }
            _ => {}
        }
    }

    pub(super) fn record_commonjs_pattern(
        &mut self,
        pattern: &BindingPattern<'_>,
        source: &str,
    ) -> std::collections::HashSet<String> {
        let mut bun_bound = std::collections::HashSet::new();
        let BindingPattern::ObjectPattern(object) = pattern else {
            return bun_bound;
        };
        for prop in &object.properties {
            let Some(key) = no_mistakes_ts_facts::ast::property_key_name(&prop.key) else {
                continue;
            };
            for local in binding_names(&prop.value) {
                self.const_strings
                    .bind_mock_http(source, key.as_ref(), &local);
                self.commonjs_plugins
                    .insert(local.clone(), (source.into(), key.to_string()));
                if commonjs_property_is_framework(source, key.as_ref()) {
                    self.record_commonjs_module(&local, source);
                }
                if matches!(
                    source,
                    "@nestjs/common"
                        | "path"
                        | "node:path"
                        | "fastify-plugin"
                        | "@fastify/autoload"
                ) {
                    self.facts.imports.push(ImportBinding {
                        local: local.clone(),
                        imported: key.as_ref().to_string(),
                        source: source.to_string(),
                    });
                }
                if source == "bun" && key.as_ref() == "serve" {
                    self.bun.bun_serve_names.insert(local.clone());
                    bun_bound.insert(local.clone());
                }
                if is_client_http_module(source) {
                    self.client_http_names.insert(local);
                }
            }
        }
        bun_bound
    }

    pub(super) fn record_destructured_bindings(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        let BindingPattern::ObjectPattern(_) = pattern else {
            return;
        };
        let is_client = self.client_http_module_from_expr(init) || self.client_http_from_expr(init);
        let binding = self.binding_from_expr(init);
        for name in binding_names(pattern) {
            if is_client {
                self.client_http_names.insert(name.clone());
            }
            if let Some(binding) = &binding {
                self.facts.bindings.insert(name, binding.clone());
            }
        }
    }

    pub(super) fn record_ts_import_equals(&mut self, import: &TSImportEqualsDeclaration<'_>) {
        let Some(source) = super::commonjs::ts_external_module_reference(&import.module_reference)
        else {
            return;
        };
        let local = import.id.name.as_str();
        self.record_commonjs_module(local, source.as_ref());
        if is_client_http_module(source.as_ref()) {
            self.client_http_names.insert(local.to_string());
        }
        if source.as_ref() != "bun" {
            self.bun.note_lexical_binding(local);
        }
        self.facts.imports.push(ImportBinding {
            local: local.to_string(),
            imported: "default".to_string(),
            source: source.to_string(),
        });
    }
}
