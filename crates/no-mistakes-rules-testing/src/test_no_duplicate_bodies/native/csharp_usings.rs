use tree_sitter::Node;

#[derive(Default)]
pub struct CsharpUsings {
    aliases: Vec<(String, String)>,
    namespaces: Vec<String>,
}

impl CsharpUsings {
    pub fn enter_if_scope(
        &mut self,
        node: Node<'_>,
        source: &str,
        conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    ) -> Option<(usize, usize)> {
        matches!(
            node.kind(),
            "compilation_unit" | "file_scoped_namespace_declaration" | "namespace_declaration"
        )
        .then(|| self.enter_scope(node, source, conditional))
    }

    pub fn leave_if_scope(&mut self, mark: Option<(usize, usize)>) {
        if let Some(mark) = mark {
            self.leave_scope(mark);
        }
    }

    pub fn enter_scope(
        &mut self,
        scope: Node<'_>,
        source: &str,
        conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    ) -> (usize, usize) {
        let mark = (self.aliases.len(), self.namespaces.len());
        self.push_direct_usings(scope, source, conditional);
        if scope.kind() == "namespace_declaration" {
            if let Some(body) = scope.child_by_field_name("body") {
                self.push_direct_usings(body, source, conditional);
            }
        }
        mark
    }

    pub fn leave_scope(&mut self, mark: (usize, usize)) {
        self.aliases.truncate(mark.0);
        self.namespaces.truncate(mark.1);
    }

    fn push_direct_usings(
        &mut self,
        container: Node<'_>,
        source: &str,
        conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    ) {
        let mut cursor = container.walk();
        for child in container.named_children(&mut cursor) {
            if child.kind() == "using_directive"
                && conditional.guards_at(child.start_byte()).is_empty()
            {
                self.push_using_directive(child, source);
            }
        }
    }

    fn push_using_directive(&mut self, node: Node<'_>, source: &str) {
        let mut cursor = node.walk();
        let is_static = node.children(&mut cursor).any(|c| c.kind() == "static");
        if is_static {
            return;
        }
        let alias = node
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            .map(normalize_cs_name);
        let target = node
            .named_children(&mut cursor)
            .filter(|n| !n.is_extra())
            .last()
            .and_then(|n| source.get(n.byte_range()))
            .map(normalize_cs_name);
        if let Some(target) = target {
            if let Some(alias) = alias {
                self.aliases.push((alias, target));
            } else {
                self.namespaces.push(target);
            }
        }
    }

    pub fn resolve_attr(&self, raw: &str) -> Vec<String> {
        let compact: String = raw.split_whitespace().collect();
        if let Some(global) = compact.strip_prefix("global::") {
            let normalized = global.replace('@', "").replace("::", ".");
            return vec![strip_attr_suffix(&normalized)];
        }
        let name = compact.replace('@', "").replace("::", ".");
        let mut out = Vec::new();
        let head = name.split('.').next().unwrap_or("");
        for (alias, target) in self.aliases.iter().rev() {
            if alias == head {
                let tail = &name[head.len()..];
                out.push(strip_attr_suffix(&format!("{target}{tail}")));
                return out;
            }
        }
        let short = strip_attr_suffix(&name);
        out.push(short.clone());
        for ns in &self.namespaces {
            out.push(format!("{ns}.{short}"));
        }
        out
    }
}

fn normalize_cs_name(raw: &str) -> String {
    let compact: String = raw.split_whitespace().collect();
    let trimmed = compact.strip_prefix("global::").unwrap_or(&compact);
    trimmed.replace('@', "").replace("::", ".")
}

fn strip_attr_suffix(name: &str) -> String {
    name.strip_suffix("Attribute").unwrap_or(name).to_string()
}
