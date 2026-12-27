use super::{LoopCall, Scan};
use tree_sitter::{Language, Node, Parser};

mod callbacks;
mod calls;
mod elixir;
mod go;
mod go_package;
pub use go_package::project_go_directory;
mod ruby;
mod scope_context;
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
    parse(source, &language).map_or_else(
        || Scan {
            unparseable: true,
            ..Scan::default()
        },
        |tree| scan_tree(source, extension, &tree, go_package::Names::default()),
    )
}

fn parse(source: &str, language: &Language) -> Option<tree_sitter::Tree> {
    let mut parser = Parser::new();
    let tree = parser
        .set_language(language)
        .ok()
        .and_then(|()| parser.parse(source, None));
    tree.filter(|tree| !no_mistakes_rule_kernel::syntax::has_syntax_error(tree.root_node()))
}

fn scan_tree<'a>(
    source: &'a str,
    extension: &'a str,
    tree: &tree_sitter::Tree,
    package: go_package::Names<'a>,
) -> Scan {
    let (mut function_values, go_types) = scopes::declarations(tree.root_node(), source, extension);
    function_values.extend(package.functions);
    let mut walker = Walker {
        source,
        extension,
        scan: Scan::default(),
        function_values,
        go_types,
        go_imports: if extension == "go" {
            go::Imports::collect(tree.root_node(), source, package.other)
        } else {
            Default::default()
        },
        possible_bindings: Vec::new(),
        ruby_locals: ruby::locals(extension, tree.root_node(), source),
    };
    let context = walker.with_bindings(tree.root_node(), Context::default());
    walker.walk(tree.root_node(), context);
    walker.scan
}

#[derive(Clone, Copy, Default)]
struct Context {
    function: Option<usize>,
    binding_scope: Option<usize>,
    repeated: Option<&'static str>,
    iterator_argument: bool,
}

struct Walker<'source> {
    source: &'source str,
    extension: &'source str,
    scan: Scan,
    go_imports: go::Imports<'source>,
    go_types: std::collections::HashSet<&'source str>,
    function_values: std::collections::HashSet<&'source str>,
    possible_bindings: Vec<std::collections::HashSet<&'source str>>,
    ruby_locals: ruby::Locals<'source>,
}

impl Walker<'_> {
    fn walk(&mut self, node: Node<'_>, context: Context) {
        if matches!(self.extension, "ex" | "exs") && self.walk_elixir(node, context) {
            return;
        }
        if let Some((name, body)) = syntax::function_name(node).zip(syntax::function_body(node)) {
            let function = self.enter_function(
                scopes::definition_name(node, text(name, self.source)),
                syntax::parameters(node),
                context,
            );
            let function = self.with_bindings(node, function);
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

        if self.extension == "rb"
            && (context.repeated.is_some() || context.function.is_some())
            && ruby::possible_bare_call(node, self.source, &self.ruby_locals)
        {
            self.record(node, "<expr>", context);
        }
        let callee = calls::callee(node, self.source, &self.go_types);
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

    fn record(&mut self, node: Node<'_>, callee: &str, context: Context) {
        if self.extension == "go" && self.predeclared(callee, context) {
            return;
        }
        let resolved = self.package_call(callee, context);
        let function = context.function.map(|index| &self.scan.functions[index]);
        if let Some(function) = function {
            self.scan.body_calls.push((
                function.clone(),
                resolved
                    .clone()
                    .unwrap_or_else(|| super::Target::named(callee)),
            ));
        }
        if let Some(construct) = context.repeated {
            let shadowed = self.could_shadow(callee, context);
            self.scan.loops.push(LoopCall {
                resolved,
                awaited: false,
                line: node.start_position().row as u32 + 1,
                callee: callee.to_owned(),
                construct,
                shadowed,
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
