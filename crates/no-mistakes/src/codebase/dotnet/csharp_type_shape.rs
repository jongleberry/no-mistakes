use tree_sitter::Node;

/// A syntactic C# type reference. Generic arguments are retained for
/// collection element inference while identity matching uses only the
/// qualified type name; type arguments never make a receiver more certain.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CSharpTypeShape {
    pub name: String,
    pub qualifier: Option<String>,
    pub arguments: Vec<CSharpTypeShape>,
    pub array_rank: usize,
}

impl CSharpTypeShape {
    pub(crate) fn simple(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            qualifier: None,
            arguments: Vec::new(),
            array_rank: 0,
        }
    }

    pub(crate) fn canonical_name(&self) -> String {
        let mut name = match &self.qualifier {
            Some(qualifier) if !qualifier.is_empty() => {
                format!("{}.{}", qualifier, self.name)
            }
            _ => self.name.clone(),
        };
        for _ in 0..self.array_rank {
            name.push_str("[]");
        }
        name
    }

    pub(crate) fn is_dynamic(&self) -> bool {
        self.qualifier.is_none() && self.name == "dynamic"
    }

    pub(crate) fn collection_element(&self) -> Option<Self> {
        if self.array_rank > 0 {
            let mut element = self.clone();
            element.array_rank -= 1;
            return Some(element);
        }
        if self.arguments.is_empty() {
            return None;
        }
        let one = matches!(
            self.name.as_str(),
            "IEnumerable"
                | "IReadOnlyCollection"
                | "IReadOnlyList"
                | "ICollection"
                | "IList"
                | "List"
                | "HashSet"
                | "ISet"
        );
        if one && self.arguments.len() == 1 {
            return self.arguments.first().cloned();
        }
        if self.is_dictionary() && self.arguments.len() == 2 {
            return self.arguments.last().cloned();
        }
        None
    }

    pub(crate) fn foreach_element(&self) -> Option<Self> {
        if self.array_rank == 0 && self.is_dictionary() && self.arguments.len() == 2 {
            return Some(CSharpTypeShape {
                name: "KeyValuePair".into(),
                qualifier: Some("System.Collections.Generic".into()),
                arguments: self.arguments.clone(),
                array_rank: 0,
            });
        }
        self.collection_element()
    }

    fn is_dictionary(&self) -> bool {
        matches!(
            self.name.as_str(),
            "Dictionary" | "IDictionary" | "IReadOnlyDictionary"
        )
    }
}

pub(crate) fn type_shape(node: Node<'_>, source: &str) -> Option<CSharpTypeShape> {
    match node.kind() {
        "identifier" | "predefined_type" => {
            let name = clean(node, source);
            (name != "var" && !name.is_empty()).then(|| CSharpTypeShape::simple(name))
        }
        "generic_name" => generic_shape(node, source),
        "qualified_name" => qualified_shape(node, source),
        "alias_qualified_name" => node
            .child_by_field_name("name")
            .and_then(|name| type_shape(name, source)),
        "nullable_type" | "ref_type" | "scoped_type" => node
            .named_child(0)
            .and_then(|child| type_shape(child, source)),
        "array_type" => {
            let mut shape = node
                .named_child(0)
                .and_then(|child| type_shape(child, source))?;
            shape.array_rank += 1;
            Some(shape)
        }
        _ => None,
    }
}

fn generic_shape(node: Node<'_>, source: &str) -> Option<CSharpTypeShape> {
    let mut cursor = node.walk();
    let children: Vec<_> = node.named_children(&mut cursor).collect();
    let name = children
        .iter()
        .find(|child| child.kind() == "identifier")
        .map(|child| clean(*child, source))?;
    let arguments = children
        .iter()
        .find(|child| child.kind() == "type_argument_list")
        .map(|list| {
            let mut cursor = list.walk();
            list.named_children(&mut cursor)
                .filter_map(|child| type_shape(child, source))
                .collect()
        })
        .unwrap_or_default();
    Some(CSharpTypeShape {
        name,
        qualifier: None,
        arguments,
        array_rank: 0,
    })
}

fn qualified_shape(node: Node<'_>, source: &str) -> Option<CSharpTypeShape> {
    let name_node = node.child_by_field_name("name").or_else(|| {
        let mut cursor = node.walk();
        node.named_children(&mut cursor).last()
    })?;
    let mut shape = type_shape(name_node, source)?;
    let mut cursor = node.walk();
    let first = node.named_children(&mut cursor).next()?;
    if first.id() == name_node.id() {
        return Some(shape);
    }
    let prefix = flattened_name(first, source);
    if prefix.is_empty() {
        return None;
    }
    shape.qualifier = Some(match shape.qualifier {
        Some(rest) if !rest.is_empty() => format!("{prefix}.{rest}"),
        _ => prefix,
    });
    Some(shape)
}

fn flattened_name(node: Node<'_>, source: &str) -> String {
    source[node.byte_range()]
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

fn clean(node: Node<'_>, source: &str) -> String {
    source[node.byte_range()]
        .trim_start_matches('@')
        .to_string()
}
