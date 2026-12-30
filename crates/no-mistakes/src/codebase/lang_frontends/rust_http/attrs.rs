use crate::codebase::lang_frontends::http_evidence::{
    normalize_http_method, normalize_route_path, NativeRouteFact,
};
use std::collections::HashMap;
use syn::visit::{self, Visit};
use syn::{Attribute, ItemFn, LitStr};

pub(super) fn collect_attr_routes(parsed: &syn::File) -> HashMap<String, Vec<NativeRouteFact>> {
    let mut collector = AttrCollector::default();
    collector.visit_file(parsed);
    collector.routes
}

#[derive(Default)]
struct AttrCollector {
    mod_stack: Vec<String>,
    routes: HashMap<String, Vec<NativeRouteFact>>,
}

impl<'ast> Visit<'ast> for AttrCollector {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if item.content.is_some() {
            self.mod_stack.push(item.ident.to_string());
            visit::visit_item_mod(self, item);
            self.mod_stack.pop();
        }
    }

    fn visit_item_fn(&mut self, func: &'ast ItemFn) {
        let handler = func.sig.ident.to_string();
        let key = if self.mod_stack.is_empty() {
            handler.clone()
        } else {
            format!("{}::{handler}", self.mod_stack.join("::"))
        };
        for attr in &func.attrs {
            if let Some((method, path)) = parse_route_attr(attr) {
                let is_rocket = attr
                    .path()
                    .segments
                    .first()
                    .is_some_and(|s| s.ident == "rocket");
                let implicit_head = is_rocket && method == "GET";
                self.routes
                    .entry(key.clone())
                    .or_default()
                    .push(NativeRouteFact {
                        method,
                        path,
                        handler: handler.clone(),
                        line: attr.pound_token.span.start().line,
                        implicit_head,
                    });
            }
        }
        visit::visit_item_fn(self, func);
    }
}

fn parse_route_attr(attr: &Attribute) -> Option<(String, String)> {
    let last = attr.path().segments.last()?.ident.to_string();
    if !matches!(
        last.as_str(),
        "get" | "post" | "put" | "patch" | "delete" | "head" | "options"
    ) {
        return None;
    }
    let meta = attr.meta.require_list().ok()?;
    let lit = meta.parse_args_with(|input: syn::parse::ParseStream<'_>| {
        let path: LitStr = input.parse()?;
        // Consume any trailing Rocket/Actix options like `, data = "<input>"`.
        while !input.is_empty() {
            let _: proc_macro2::TokenTree = input.parse()?;
        }
        Ok(path)
    });
    let path = lit.ok()?.value();
    if !path.starts_with('/') {
        return None;
    }
    Some((normalize_http_method(&last), normalize_route_path(&path)))
}
