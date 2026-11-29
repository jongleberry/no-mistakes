use super::{LoopCall, Scan};
use tree_sitter::{Language, Node, Parser};

mod calls;
mod elixir;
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
}

impl Walker<'_> {
    fn walk(&mut self, node: Node<'_>, context: Context) {
        if matches!(self.extension, "ex" | "exs") && self.walk_elixir(node, context) {
            return;
        }
        if let Some((name, body)) = syntax::function_name(node).zip(syntax::function_body(node)) {
            let function = self.enter_function(
                text(name, self.source).to_owned(),
                syntax::parameters(node),
                context,
            );
            for child in children(node) {
                self.walk(child, if child == body { function } else { context });
            }
            return;
        }

        if syntax::closure(node) {
            let scope = if context.iterator_argument {
                Context {
                    repeated: Some("each"),
                    iterator_argument: false,
                    ..context
                }
            } else {
                self.enter_closure(node, context)
            };
            for child in children(node) {
                self.walk(child, scope);
            }
            return;
        }

        let callee = calls::callee(node, self.source);
        if let Some(callee) = &callee {
            self.record(node, callee, context);
        }
        let callback = callee
            .as_deref()
            .and_then(|callee| super::split_separator(callee).map(|(_, method)| method))
            .filter(|method| matches!(*method, "each" | "each_with_index" | "forEach"));
        for child in children(node) {
            let scope = if callback.is_some() && syntax::iterator_body(node, child) {
                Context {
                    repeated: Some("each"),
                    ..context
                }
            } else if syntax::is_repeated_child(self.extension, node, child) {
                Context {
                    repeated: syntax::construct(node),
                    ..context
                }
            } else {
                Context {
                    iterator_argument: (context.iterator_argument || callback.is_some())
                        && syntax::callback_position(node, child),
                    ..context
                }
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
