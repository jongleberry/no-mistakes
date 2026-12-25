use super::{Order, Runs, Shell};
use tree_sitter::Node;

mod branches;
mod jump;
mod list;
mod rounds;

/// Reads the wrapped commands of one text in the order Bash runs them.
struct Reader<'a> {
    order: &'a Order,
    source: &'a str,
    shell: &'a Shell,
}

impl Order {
    /// What `root` starts. Its functions go to `shell`, where a call finds them.
    pub(in super::super) fn read(&self, root: Node<'_>, source: &str, shell: &Shell) -> Runs {
        let order = self;
        Reader {
            order,
            source,
            shell,
        }
        .node(root)
    }
}

impl Reader<'_> {
    fn node(&self, node: Node<'_>) -> Runs {
        let children = children(node);
        match node.kind() {
            "function_definition" => self.define(node, children),
            "subshell" | "command_substitution" | "process_substitution" => {
                Runs::Subshell(Box::new(self.in_turn(node, children)))
            }
            // Each side is a subshell, and `|` waits for all of them.
            "pipeline" => Runs::Beside(Box::new(Runs::none()), self.each(children)),
            "list" => self.list(node),
            "while_statement" | "c_style_for_statement" => {
                let (body, condition) = split_body(children);
                repeated(self.sequence(condition), self.sequence(body))
            }
            "for_statement" => {
                // Bash expands the word list once.
                let (body, list) = split_body(children);
                let body = self.sequence(body);
                let rounds = match rounds::of(node, self.source) {
                    Some(rounds) => Runs::Times(rounds, Box::new(body)),
                    None => repeated(Runs::none(), body),
                };
                Runs::in_turn(vec![self.sequence(list), rounds])
            }
            "if_statement" => self.branches(node),
            "case_statement" => self.arms(children),
            "command" => {
                let runs = self.in_turn(node, children);
                match jump::of(node, self.source, self.shell) {
                    Some(jump) => Runs::in_turn(vec![runs, jump]),
                    None => runs,
                }
            }
            _ => self.in_turn(node, children),
        }
    }

    fn each(&self, nodes: Vec<Node<'_>>) -> Vec<Runs> {
        nodes.into_iter().map(|node| self.node(node)).collect()
    }

    /// One after another, except the ones that `&` puts in the background.
    fn sequence(&self, nodes: Vec<Node<'_>>) -> Runs {
        let mut runs = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            let part = self.node(*node);
            let next = nodes.get(index + 1);
            if next.is_some_and(|next| next.kind() == "&") {
                self.shell.jobs.set(true);
                runs.push(Runs::Background(Box::new(part)));
            } else {
                runs.push(part);
            }
        }
        Runs::in_turn(runs)
    }

    /// A body runs where the function is called, not where it is defined.
    fn define(&self, node: Node<'_>, children: Vec<Node<'_>>) -> Runs {
        let body = Runs::in_turn(self.each(children));
        if let Some(name) = node.child_by_field_name("name") {
            let name = self.source[name.byte_range()].to_string();
            let mut bodies = self.shell.bodies.borrow_mut();
            bodies.entry(name).or_default().push(body);
        }
        Runs::none()
    }

    /// The children one after another, and then what `node` itself starts.
    /// `<(a)` runs beside its command, and so does `b` in `a <<EOF | b`, which
    /// the grammar puts inside the redirect. It puts `&& b` there too.
    fn in_turn(&self, node: Node<'_>, nodes: Vec<Node<'_>>) -> Runs {
        let mut plain = Vec::new();
        let mut beside = Vec::new();
        let mut rest = Vec::new();
        for child in nodes {
            let redirect = matches!(child.kind(), "file_redirect" | "heredoc_redirect");
            if !redirect {
                if child.kind() == "process_substitution" {
                    beside.push(self.node(child));
                } else {
                    plain.push(child);
                }
                continue;
            }
            let mut operator = None;
            for part in children(child) {
                match part.kind() {
                    "&&" | "||" => operator = Some(part.kind() == "&&"),
                    "process_substitution" | "pipeline" => beside.push(self.node(part)),
                    // Bash expands the body before either side of `&&` or `||`.
                    "heredoc_body" => plain.push(part),
                    _ => match operator {
                        Some(and) => rest.push((and, self.node(part))),
                        None => plain.push(part),
                    },
                }
            }
        }
        let mut runs = vec![self.sequence(plain)];
        let started = self.order.started.borrow_mut().remove(&node.id());
        runs.extend(started.unwrap_or_default());
        let mut runs = Runs::in_turn(runs);
        if !beside.is_empty() {
            runs = Runs::Beside(Box::new(runs), beside);
        }
        if rest.is_empty() {
            return runs;
        }
        Runs::List(Box::new(runs), rest)
    }
}

fn repeated(condition: Runs, body: Runs) -> Runs {
    Runs::Repeated(Box::new(condition), Box::new(body))
}

/// The `do` group of a loop, and what is before it.
fn split_body(children: Vec<Node<'_>>) -> (Vec<Node<'_>>, Vec<Node<'_>>) {
    children
        .into_iter()
        .partition(|child| matches!(child.kind(), "do_group" | "compound_statement"))
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}
