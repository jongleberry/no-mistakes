use super::super::{imports::Declarations, messenger::effective_methods, LangFactMap};
use super::{children, defaults, mappings, LangFileFacts, Mapping, Node};
use std::path::PathBuf;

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
        let mut output = LangFileFacts::default();
        let (methods, _) = effective_methods(ty, facts, declarations, &file.package);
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
        let file = facts
            .files
            .get_mut(&controller.path)
            .expect("recorded controller");
        file.routes.extend(output.routes);
        file.route_diagnostics.extend(output.route_diagnostics);
    }
}
