use super::{Order, Runs, Shell};
use tree_sitter::Node;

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
            "pipeline" => Runs::Longest(self.each(children)),
            "while_statement" | "c_style_for_statement" => repeated(self.each(children)),
            "for_statement" => {
                // Bash expands the word list once.
                let (body, list) = children
                    .into_iter()
                    .partition(|child| child.kind() == "do_group");
                let mut runs = self.each(list);
                runs.push(repeated(self.each(body)));
                Runs::InTurn(runs)
            }
            "if_statement" => self.branches(node),
            "case_statement" => self.arms(children),
            _ => self.in_turn(node, children),
        }
    }

    fn each(&self, nodes: Vec<Node<'_>>) -> Vec<Runs> {
        nodes.into_iter().map(|node| self.node(node)).collect()
    }

    /// A body runs where the function is called, not where it is defined.
    fn define(&self, node: Node<'_>, children: Vec<Node<'_>>) -> Runs {
        let body = Runs::InTurn(self.each(children));
        if let Some(name) = node.child_by_field_name("name") {
            let name = self.source[name.byte_range()].to_string();
            let mut bodies = self.shell.bodies.borrow_mut();
            bodies.entry(name).or_default().push(body);
        }
        Runs::none()
    }

    /// The children one after another, and then what `node` itself starts.
    /// `<(a)` runs beside its command, and so does `b` in `a <<EOF | b`, which
    /// the grammar puts inside the redirect.
    fn in_turn(&self, node: Node<'_>, nodes: Vec<Node<'_>>) -> Runs {
        let mut runs = Vec::new();
        let mut beside = Vec::new();
        for child in nodes {
            let redirect = matches!(child.kind(), "file_redirect" | "heredoc_redirect");
            let parts = if redirect {
                self::children(child)
            } else {
                vec![child]
            };
            for part in parts {
                let concurrent = part.kind() == "process_substitution"
                    || (redirect && part.kind() == "pipeline");
                let list = if concurrent { &mut beside } else { &mut runs };
                list.push(self.node(part));
            }
        }
        let started = self.order.started.borrow_mut().remove(&node.id());
        runs.extend(started.unwrap_or_default());
        beside.push(Runs::InTurn(runs));
        Runs::Longest(beside)
    }

    /// Each condition runs only after the ones before it failed, and one branch
    /// runs at most.
    fn branches(&self, node: Node<'_>) -> Runs {
        let mut clauses = vec![node];
        clauses.extend(children(node).into_iter().filter(|child| is_clause(*child)));
        let mut rest = Runs::none();
        for clause in clauses.into_iter().rev() {
            let parts = children(clause);
            let then = parts.iter().position(|part| part.kind() == "then");
            let (condition, branch) = parts.split_at(then.unwrap_or(parts.len()));
            let branch = branch.iter().copied().filter(|part| !is_clause(*part));
            let branch = Runs::InTurn(self.each(branch.collect()));
            let mut runs = self.each(condition.to_vec());
            runs.push(Runs::Longest(vec![branch, rest]));
            rest = Runs::InTurn(runs);
        }
        rest
    }

    /// One arm runs, and the next ones too while an arm ends in `;&` or `;;&`.
    fn arms(&self, nodes: Vec<Node<'_>>) -> Runs {
        let mut runs = Vec::new();
        let mut arms = Vec::new();
        let mut arm = Vec::new();
        for node in nodes {
            if node.kind() != "case_item" {
                runs.push(self.node(node));
                continue;
            }
            arm.push(self.node(node));
            if node.child_by_field_name("fallthrough").is_none() {
                arms.push(Runs::InTurn(std::mem::take(&mut arm)));
            }
        }
        arms.push(Runs::InTurn(arm));
        runs.push(Runs::Longest(arms));
        Runs::InTurn(runs)
    }
}

fn repeated(body: Vec<Runs>) -> Runs {
    Runs::Repeated(Box::new(Runs::InTurn(body)))
}

fn is_clause(node: Node<'_>) -> bool {
    matches!(node.kind(), "elif_clause" | "else_clause")
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}
