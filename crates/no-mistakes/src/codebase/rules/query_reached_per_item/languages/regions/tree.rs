use super::{LoopCall, Scan};
use tree_sitter::{Language, Node, Parser};

mod callbacks;
mod calls;
mod elixir;
mod scopes;
mod syntax;

pub(super) fn scan(source: &str, extension: &str) -> Scan {
    let language: Language = match extension {
        "cs" => tree_sitter_c_sharp::LANGUAGE.into(),
        "dart" => tree_sitter_dart::LANGUAGE.into(),
        "ex" | "exs" => tree_sitter_elixir::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        "java" => tree_sitter_java::LANGUAGE.into(),
        "kt" => tree_sitter_kotlin_ng::LANGUAGE.into(),
        "php" => tree_sitter_php::LANGUAGE_PHP.into(),
        "rb" => tree_sitter_ruby::LANGUAGE.into(),
        "swift" => tree_sitter_swift::LANGUAGE.into(),
        _ => return Scan::default(),
    };
    let mut parser = Parser::new();
    let tree = parser
        .set_language(&language)
        .ok()
        .and_then(|()| parser.parse(source, None));
    let Some(tree) = tree.filter(|tree| !tree.root_node().has_error()) else {
        return Scan {
            unparseable: true,
            ..Scan::default()
        };
    };

    let mut walker = Walker {
        source,
        extension,
        scan: Scan::default(),
        function_values: scopes::function_values(tree.root_node(), source),
    };
    walker.walk(tree.root_node(), Context::default());
    walker.scan
}

#[derive(Clone, Copy, Default)]
struct Context {
    function: Option<usize>,
    repeated: Option<&'static str>,
    iterator_argument: bool,
}

struct Walker<'source> {
    source: &'source str,
    extension: &'source str,
    scan: Scan,
    function_values: std::collections::HashSet<&'source str>,
}

impl Walker<'_> {
    fn walk(&mut self, node: Node<'_>, context: Context) {
        if matches!(self.extension, "ex" | "exs") && self.walk_elixir(node, context) {
            return;
        }
        if let Some((name, body)) = syntax::function_name(node).zip(syntax::function_body(node)) {
            let mut bindings = syntax::parameters(node);
            scopes::local_bindings(body, &mut bindings);
            let function = self.enter_function(
                scopes::definition_name(node, text(name, self.source)),
                bindings,
                context,
            );
            let parameters = syntax::parameter_list(node);
            let mut cursor = node.walk();
            let defaults: Vec<_> = node
                .children_by_field_name("default_value", &mut cursor)
                .collect();
            for child in children(node) {
                let scope =
                    if child == body || Some(child) == parameters || defaults.contains(&child) {
                        function
                    } else {
                        context
                    };
                self.walk(child, scope);
            }
            return;
        }

        if syntax::closure(node) {
            let scope = self.closure_context(node, context);
            for child in children(node) {
                self.walk(child, scope);
            }
            return;
        }

        let callee = calls::callee(node, self.source);
        if let Some(callee) = &callee {
            self.record(node, callee, context);
        }
        if let Some(callee) = callee
            .as_deref()
            .filter(|callee| super::iterators::tree(self.extension, callee))
        {
            self.walk_iterator(node, callee, context);
            return;
        }
        if callee.is_some() {
            self.report_unknown_callbacks(node, context);
        }
        for child in children(node) {
            let scope = if callee.is_some() && syntax::iterator_body(node, child) {
                self.enter_closure(child, context)
            } else if syntax::is_repeated_child(self.extension, node, child) {
                Context {
                    repeated: syntax::construct(node),
                    ..context
                }
            } else {
                context
            };
            self.walk(child, scope);
        }
    }

    fn enter_function(
        &mut self,
        name: String,
        parameters: Vec<Node<'_>>,
        outer: Context,
    ) -> Context {
        let mut shadows = parameters
            .into_iter()
            .map(|parameter| {
                text(parameter, self.source)
                    .trim_start_matches('$')
                    .to_owned()
            })
            .collect::<Vec<_>>();
        if let Some(outer) = outer.function {
            shadows.extend(self.scan.shadows[outer].1.iter().cloned());
        }
        let function = self.scan.functions.len();
        self.scan.functions.push(name.clone());
        self.scan.shadows.push((name, shadows));
        Context {
            function: Some(function),
            ..Context::default()
        }
    }

    fn closure_context(&mut self, node: Node<'_>, context: Context) -> Context {
        if context.iterator_argument {
            Context {
                repeated: Some("each"),
                iterator_argument: false,
                ..context
            }
        } else {
            self.enter_closure(node, context)
        }
    }

    fn enter_closure(&mut self, node: Node<'_>, outer: Context) -> Context {
        let point = node.start_position();
        let name = format!("<closure:{}:{}>", point.row + 1, point.column + 1);
        self.enter_function(name, syntax::parameters(node), outer)
    }

    fn record(&mut self, node: Node<'_>, callee: &str, context: Context) {
        let function = context.function.map(|index| &self.scan.functions[index]);
        if let Some(function) = function {
            self.scan
                .body_calls
                .push((function.clone(), callee.to_owned()));
        }
        if let Some(construct) = context.repeated {
            self.scan.loops.push(LoopCall {
                line: node.start_position().row as u32 + 1,
                callee: callee.to_owned(),
                construct,
                shadowed: false,
                function: function.cloned().unwrap_or_else(|| "<module>".to_owned()),
            });
        }
    }
}

fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..node.named_child_count()).filter_map(move |index| node.named_child(index as u32))
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
}
