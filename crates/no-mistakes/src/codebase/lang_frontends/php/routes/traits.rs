use super::super::{imports::Declarations, messenger::effective_methods_missing, LangFactMap};
use super::{children, defaults, mappings, LangFileFacts, Mapping, Node};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) type Autoloads = BTreeMap<Option<String>, BTreeSet<String>>;

struct Controller {
    path: PathBuf,
    qualified: String,
    name: String,
    line: usize,
    prefixes: Vec<Mapping>,
}

#[derive(Default)]
pub(in crate::codebase::lang_frontends::php) struct Contributions(Vec<Controller>);

impl Contributions {
    pub(super) fn record(
        &mut self,
        class: Node<'_>,
        body: Node<'_>,
        source: &str,
        file: &mut LangFileFacts,
        prefixes: Vec<Mapping>,
    ) {
        let Some(name) = class.child_by_field_name("name") else {
            return;
        };
        let Some(mut symbols) = file.php_names.take() else {
            return;
        };
        if let Some((qualified, ty)) = symbols
            .messenger
            .iter_mut()
            .find(|(_, ty)| ty.start == class.start_byte())
        {
            for method in children(body).filter(|n| n.kind() == "method_declaration") {
                let Some(id) = method.child_by_field_name("name") else {
                    continue;
                };
                let handler = &source[id.byte_range()];
                if let Some(entry) = ty.methods.get_mut(&handler.to_ascii_lowercase()) {
                    entry.parameter_defaults = defaults::parameters(method, source);
                    entry.routes = mappings(method, source, file)
                        .into_iter()
                        .map(|r| (handler.to_owned(), r))
                        .collect();
                }
            }
            if !ty.is_trait && !children(class).any(|n| n.kind() == "abstract_modifier") {
                self.0.push(Controller {
                    path: file.path.clone(),
                    qualified: qualified.clone(),
                    name: source[name.byte_range()].into(),
                    line: name.start_position().row + 1,
                    prefixes,
                });
            }
        }
        file.php_names = Some(symbols);
    }
}

// Resolve on the concrete controller before directory imports are applied.
pub(super) fn link(
    facts: &mut LangFactMap,
    declarations: &Declarations,
    details: Vec<Contributions>,
    autoloads: &Autoloads,
) {
    let empty = Mapping {
        paths: vec![String::new()],
        ..Default::default()
    };
    for controller in details.into_iter().flat_map(|d| d.0) {
        let file = &facts.files[&controller.path];
        let ty = &file
            .php_names
            .as_ref()
            .expect("recorded controller")
            .messenger[&controller.qualified];
        let mut output = LangFileFacts {
            path: controller.path.clone(),
            ..Default::default()
        };
        let (methods, missing) = effective_methods_missing(ty, facts, declarations, &file.package);
        let has_routes = methods.values().any(|method| !method.routes.is_empty());
        for (name, method) in methods {
            let params = &method.parameter_defaults;
            if name == "__invoke" && !has_routes {
                for prefix in &controller.prefixes {
                    defaults::emit(prefix, &empty, params, &controller.name, &mut output);
                }
            }
            for (original, mapping) in &method.routes {
                let handler = if original.eq_ignore_ascii_case(name) {
                    original
                } else {
                    name
                };
                let mut route = mapping.clone();
                if !ty.methods.contains_key(name) {
                    route.line = controller.line;
                }
                if controller.prefixes.is_empty() {
                    defaults::emit(&route, &empty, params, handler, &mut output);
                }
                for prefix in &controller.prefixes {
                    defaults::emit(&route, prefix, params, handler, &mut output);
                }
            }
        }
        let application_missing = missing.iter().any(|name| {
            let controller_root = controller.qualified.split('.').next().unwrap_or_default();
            !name.contains('.')
                || name.split('.').next() == Some(controller_root)
                || autoloads.get(&file.package).is_some_and(|roots| {
                    roots
                        .iter()
                        .any(|root| root.is_empty() || name.starts_with(root))
                })
        });
        let file = facts
            .files
            .get_mut(&controller.path)
            .expect("recorded controller");
        if application_missing {
            file.route_diagnostics.push((
                controller.line,
                "Symfony controller parent or trait is unresolved. Inherited routes may be missing."
                    .into(),
            ));
        }
        file.routes.extend(output.routes);
        file.route_diagnostics.extend(output.route_diagnostics);
        file.route_diagnostics.sort();
        file.route_diagnostics.dedup();
        for (line, handlers) in output.mount_handlers {
            file.mount_handlers
                .entry(line)
                .or_default()
                .extend(handlers);
        }
    }
}
