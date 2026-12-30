use super::super::LangFactMap;
use super::{children, mappings, LangFileFacts, Mapping, Node};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Default)]
pub(in crate::codebase::lang_frontends::php) struct Contributions {
    definitions: Vec<(String, Vec<(String, Mapping)>)>,
    consumers: Vec<(PathBuf, String, usize, Vec<Mapping>)>,
    package: Option<String>,
}

impl Contributions {
    pub(super) fn record(
        &mut self,
        class: Node<'_>,
        body: Node<'_>,
        source: &str,
        file: &mut LangFileFacts,
        prefixes: &[Mapping],
    ) {
        let Some(name) = class.child_by_field_name("name") else {
            return;
        };
        let short = &source[name.byte_range()];
        let Some(symbols) = &file.php_names else {
            return;
        };
        let Some((qualified, ty)) = symbols.messenger.iter().find(|(n, _)| {
            n.rsplit('.')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case(short))
        }) else {
            return;
        };
        self.package = file.package.clone();
        if ty.is_trait {
            let key = qualified.clone();
            let mut routes = vec![];
            for method in children(body).filter(|n| n.kind() == "method_declaration") {
                let Some(name) = method.child_by_field_name("name") else {
                    continue;
                };
                for route in mappings(method, source, file) {
                    routes.push((source[name.byte_range()].to_owned(), route));
                }
            }
            self.definitions.push((key, routes));
        } else {
            for used in &ty.traits {
                self.consumers.push((
                    file.path.clone(),
                    used.clone(),
                    name.start_position().row + 1,
                    prefixes.to_vec(),
                ));
            }
        }
    }
}

// Method attributes belong to the consuming controller's registration.
// Resolve imports in the configured app before applying directory loaders.
pub(super) fn link(facts: &mut LangFactMap, details: Vec<Contributions>) {
    let mut definitions = BTreeMap::new();
    let mut consumers = vec![];
    for detail in details {
        for (name, routes) in detail.definitions {
            definitions.insert((detail.package.clone(), name), routes);
        }
        consumers.extend(detail.consumers);
    }
    for (path, name, line, mut prefixes) in consumers {
        let Some(file) = facts.files.get_mut(&path) else {
            continue;
        };
        let Some(routes) = definitions.get(&(file.package.clone(), name)) else {
            continue;
        };
        if prefixes.is_empty() {
            prefixes.push(Mapping {
                paths: vec![String::new()],
                ..Default::default()
            });
        }
        for (handler, route) in routes {
            let route = Mapping {
                line,
                ..route.clone()
            };
            for prefix in &prefixes {
                route.emit(prefix, handler, file);
            }
        }
    }
}
