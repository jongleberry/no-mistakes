use super::super::literal_sql::CallCollector;
use super::scope::collect_file_shadows;
use super::types::{annotation_binding, clean_ident, Binding, Scope, ScopeEntry, UsingScope};
use super::walk::Collector;
use crate::EmbeddedSqlCall;
use tree_sitter::Node;

impl<'a> Collector<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            state: CallCollector::new(source),
            uncertain: Default::default(),
            conditional_ranges: Vec::new(),
        }
    }

    pub(super) fn into_calls(self) -> Vec<EmbeddedSqlCall> {
        self.state.into_calls()
    }

    pub(super) fn run(
        &mut self,
        root: Node<'_>,
        conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    ) {
        self.conditional_ranges = conditional.conditional_ranges();
        let mut usings = UsingScope::default();
        collect_file_shadows(root, self.state.source, &mut usings);
        self.walk_container(root, &mut usings, &mut Scope::new(), conditional);
    }

    pub(super) fn next_stamp(&mut self) -> u32 {
        self.state.next_stamp()
    }

    fn walk_container(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        scope: &mut Scope,
        conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    ) {
        let saved_usings = usings.clone();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            match child.kind() {
                "using_directive" => {
                    if conditional.guards_at(child.start_byte()).is_empty() {
                        usings.record_using(child, self.state.source);
                    }
                }
                "namespace_declaration"
                | "file_scoped_namespace_declaration"
                | "declaration_list"
                | "class_declaration"
                | "struct_declaration"
                | "record_declaration"
                | "interface_declaration" => {
                    self.walk_container(child, usings, &mut Scope::new(), conditional);
                }
                "method_declaration"
                | "operator_declaration"
                | "conversion_operator_declaration"
                | "destructor_declaration"
                | "constructor_declaration"
                | "local_function_statement"
                | "accessor_declaration" => {
                    let mut fn_scope = Scope::new();
                    self.bind_parameters(child, usings, &mut fn_scope);
                    self.walk_function_body(child, usings, &mut fn_scope);
                }
                "global_statement" => self.walk_stmt(child, usings, scope),
                "property_declaration" | "indexer_declaration" | "event_declaration" => {
                    self.walk_member(child, usings);
                }
                "field_declaration" | "event_field_declaration" => {
                    for field in child.named_children(&mut child.walk()) {
                        if field.kind() == "variable_declaration" {
                            self.walk_var_decl(field, usings, &mut Scope::new());
                        }
                    }
                }
                "parameter_list" => self.walk_defaults(child, usings),
                "base_list" => self.walk_expr(child, usings, &mut Scope::new()),
                "modifier"
                | "identifier"
                | "attribute_list"
                | "type_parameter_list"
                | "type_parameter_constraints_clause"
                | "preproc_if_in_attribute_list" => {}
                // Unknown declarations can still contain calls. Do not feed
                // them into statement flow or leak bindings to other members.
                _ => self.walk_expr(child, usings, &mut Scope::new()),
            }
        }
        *usings = saved_usings;
    }

    fn walk_member(&mut self, node: Node<'_>, usings: &mut UsingScope) {
        let saved = std::mem::take(&mut self.uncertain);
        let mut parameters = Scope::new();
        self.bind_parameters(node, usings, &mut parameters);
        if let Some(list) = node.child_by_field_name("accessors") {
            for accessor in list.named_children(&mut list.walk()) {
                if accessor.kind() == "accessor_declaration" {
                    self.walk_function_body(accessor, usings, &mut parameters.clone());
                } else {
                    self.walk_expr(accessor, usings, &mut parameters.clone());
                }
            }
        }
        if let Some(value) = node.child_by_field_name("value") {
            self.walk_expr(value, usings, &mut parameters);
        }
        self.uncertain = saved;
    }

    fn walk_defaults(&mut self, params: Node<'_>, usings: &UsingScope) {
        for param in params
            .named_children(&mut params.walk())
            .filter(|n| n.kind() == "parameter")
        {
            for child in param.named_children(&mut param.walk()) {
                if Some(child) != param.child_by_field_name("type")
                    && Some(child) != param.child_by_field_name("name")
                    && !matches!(child.kind(), "attribute_list" | "modifier")
                {
                    self.walk_expr(child, usings, &mut Scope::new());
                }
            }
        }
    }

    pub(super) fn bind_parameters(
        &mut self,
        node: Node<'_>,
        usings: &UsingScope,
        scope: &mut Scope,
    ) {
        let Some(params) = node.child_by_field_name("parameters") else {
            return;
        };
        self.walk_defaults(params, usings);
        let mut cursor = params.walk();
        for param in params
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "parameter")
        {
            let Some(name_node) = param.child_by_field_name("name") else {
                continue;
            };
            let name = clean_ident(
                self.state
                    .source
                    .get(name_node.byte_range())
                    .unwrap_or_default(),
            );
            if name.is_empty() {
                continue;
            }
            let ty = param
                .child_by_field_name("type")
                .and_then(|ty| self.state.source.get(ty.byte_range()));
            let binding = ty
                .and_then(|raw| annotation_binding(raw, usings))
                .or_else(|| ty.map(|_| Binding::Declared));
            scope.remove(name);
            if let Some(binding) = binding {
                let stamp = self.next_stamp();
                scope.insert(
                    name.to_owned(),
                    ScopeEntry {
                        binding,
                        stamp,
                        static_type: ty.map(|raw| raw.trim().to_owned()),
                    },
                );
            }
        }
    }

    pub(super) fn walk_function_body(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        scope: &mut Scope,
    ) {
        let saved = std::mem::take(&mut self.uncertain);
        for child in node.named_children(&mut node.walk()) {
            if child.kind() == "constructor_initializer" {
                self.walk_expr(child, usings, scope);
            }
        }
        if let Some(body) = node.child_by_field_name("body") {
            self.walk_stmt(body, usings, scope);
        } else if let Some(expr) = node.child_by_field_name("expression") {
            self.walk_expr(expr, usings, scope);
        }
        self.uncertain = saved;
    }
}
