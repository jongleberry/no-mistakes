#[derive(Debug, Clone)]
struct SwiftPathParameter {
    label: Option<String>,
    defaulted: bool,
    value: Option<SwiftPathTemplate>,
}

fn path_parameters(func: Node<'_>, source: &str) -> Vec<SwiftPathParameter> {
    let mut cursor = func.walk();
    func.named_children(&mut cursor)
        .filter(|node| node.kind() == "parameter")
        .map(|param| {
            let label = param
                .child_by_field_name("external_name")
                .or_else(|| param.child_by_field_name("name"))
                .map(|n| source[n.byte_range()].trim())
                .filter(|name| *name != "_")
                .map(str::to_owned);
            let defaulted = param.next_sibling().is_some_and(|n| n.kind() == "=");
            let value = param
                .next_named_sibling()
                .filter(|_| defaulted)
                .and_then(|n| eval_template(n, source, &BTreeMap::new()));
            SwiftPathParameter {
                label,
                defaulted,
                value,
            }
        })
        .collect()
}

impl SwiftPathHelper {
    pub(crate) fn apply(&self, call: &SwiftPathHelperCall) -> Option<SwiftPathTemplate> {
        let template = self.template.as_ref()?;
        let mut args = call.args.iter().peekable();
        let mut values = Vec::with_capacity(self.params.len());
        for param in &self.params {
            if args.peek().is_some_and(|(label, _)| label == &param.label) {
                values.push(args.next()?.1.clone());
            } else if param.defaulted {
                values.push(param.value.clone());
            } else {
                return None;
            }
        }
        if args.next().is_some() {
            return None;
        }
        template.compose(&values)
    }
}
